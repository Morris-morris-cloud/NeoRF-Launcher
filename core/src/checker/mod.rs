use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;

use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::foundation::cancel::NeoRFCancelToken;
use crate::foundation::hash;
use crate::network::NeoRFDownloadItem;

const NEORF_HASH_CONCURRENCY: usize = 64;

#[derive(Debug, Clone)]
pub struct NeoRFCheckProgress {
    pub checked: usize,
    pub total: usize,
}

pub type NeoRFCheckHandler = Arc<dyn Fn(&NeoRFCheckProgress) + Send + Sync>;

#[derive(Debug, Clone)]
pub struct NeoRFCheckOptions {
    pub root: PathBuf,
    pub instance: Option<String>,
    pub ignored: Vec<String>,
}

impl NeoRFCheckOptions {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            instance: None,
            ignored: Vec::new(),
        }
    }

    fn base(&self) -> PathBuf {
        match &self.instance {
            Some(instance) => self.root.join("instances").join(instance),
            None => self.root.clone(),
        }
    }

    fn ignored_set(&self) -> HashSet<String> {
        self.ignored
            .iter()
            .map(|p| neorf_normalize(p).trim_start_matches('/').to_owned())
            .collect()
    }
}

fn neorf_normalize(path: &str) -> String {
    path.replace('\\', "/")
}

fn neorf_relative_to(path: &Path, base: &Path) -> String {
    let path = neorf_normalize(&path.display().to_string());
    let base = format!(
        "{}/",
        neorf_normalize(&base.display().to_string()).trim_end_matches('/')
    );
    path.strip_prefix(&base).unwrap_or(&path).to_owned()
}

pub async fn neorf_find_missing(
    items: Vec<NeoRFDownloadItem>,
    options: &NeoRFCheckOptions,
    on_progress: NeoRFCheckHandler,
) -> Result<Vec<NeoRFDownloadItem>, tokio::task::JoinError> {
    let mut missing = Vec::new();
    let mut to_hash = Vec::new();
    let ignored = options.ignored_set();
    let base = options.base();

    for item in items {
        let Ok(metadata) = std::fs::metadata(&item.path) else {
            missing.push(item);
            continue;
        };
        if ignored.contains(&neorf_relative_to(&item.path, &base)) {
            continue;
        }
        if item.sha1.is_some() {
            match item.size {
                Some(size) if size != 0 && metadata.len() != size => missing.push(item),
                _ => to_hash.push(item),
            }
        }
    }

    if to_hash.is_empty() {
        return Ok(missing);
    }

    let total = to_hash.len();
    let checked = Arc::new(std::sync::Mutex::new(0usize));
    let semaphore = Arc::new(Semaphore::new(NEORF_HASH_CONCURRENCY));
    let mut tasks = JoinSet::new();
    for item in to_hash {
        let permit = semaphore
            .clone()
            .acquire_owned()
            .await
            .expect("semaphore closed");
        let checked = checked.clone();
        let on_progress = on_progress.clone();
        tasks.spawn_blocking(move || {
            let _permit = permit;
            let expected = item.sha1.as_deref().unwrap_or_default();
            let matches = hash::neorf_sha1_file(&item.path)
                .map(|actual| actual.eq_ignore_ascii_case(expected))
                .unwrap_or(false);
            let mut last = checked.lock().unwrap_or_else(|error| error.into_inner());
            *last += 1;
            on_progress(&NeoRFCheckProgress {
                checked: *last,
                total,
            });
            (!matches).then_some(item)
        });
    }
    while let Some(result) = tasks.join_next().await {
        if let Some(item) = result? {
            missing.push(item);
        }
    }
    Ok(missing)
}

/// Like [`neorf_find_missing`], but stops hashing when cancellation is requested.
/// Blocking hash tasks are aborted and awaited by dropping the JoinSet, so no
/// partially useful cache is written and the caller gets a prompt response.
pub async fn neorf_find_missing_cancellable(
    items: Vec<NeoRFDownloadItem>,
    options: &NeoRFCheckOptions,
    on_progress: NeoRFCheckHandler,
    cancel: &NeoRFCancelToken,
) -> Result<Vec<NeoRFDownloadItem>, NeoRFError> {
    if cancel.is_cancelled() {
        return Err(NeoRFError::Cancelled);
    }
    let mut missing = Vec::new();
    let mut to_hash = Vec::new();
    let ignored = options.ignored_set();
    let base = options.base();

    for item in items {
        if cancel.is_cancelled() {
            return Err(NeoRFError::Cancelled);
        }
        let Ok(metadata) = std::fs::metadata(&item.path) else {
            missing.push(item);
            continue;
        };
        if ignored.contains(&neorf_relative_to(&item.path, &base)) {
            continue;
        }
        if item.sha1.is_some() {
            match item.size {
                Some(size) if size != 0 && metadata.len() != size => missing.push(item),
                _ => to_hash.push(item),
            }
        }
    }
    if to_hash.is_empty() {
        return Ok(missing);
    }

    let total = to_hash.len();
    let checked = Arc::new(Mutex::new(0usize));
    let semaphore = Arc::new(Semaphore::new(NEORF_HASH_CONCURRENCY));
    let mut tasks = JoinSet::new();
    for item in to_hash {
        let permit = tokio::select! {
            biased;
            _ = cancel.cancelled() => {
                tasks.abort_all();
                return Err(NeoRFError::Cancelled);
            }
            permit = semaphore.clone().acquire_owned() => permit.expect("semaphore closed"),
        };
        let checked = checked.clone();
        let on_progress = on_progress.clone();
        let token = cancel.clone();
        tasks.spawn_blocking(move || {
            let _permit = permit;
            if token.is_cancelled() {
                return None;
            }
            let expected = item.sha1.as_deref().unwrap_or_default();
            let matches = hash::neorf_sha1_file(&item.path)
                .map(|actual| actual.eq_ignore_ascii_case(expected))
                .unwrap_or(false);
            if token.is_cancelled() {
                return None;
            }
            let mut last = checked.lock().unwrap_or_else(|error| error.into_inner());
            *last += 1;
            on_progress(&NeoRFCheckProgress {
                checked: *last,
                total,
            });
            (!matches).then_some(item)
        });
    }
    let result = loop {
        let next = tokio::select! {
            biased;
            _ = cancel.cancelled() => {
                tasks.abort_all();
                return Err(NeoRFError::Cancelled);
            }
            joined = tasks.join_next() => joined,
        };
        let Some(result) = next else {
            break Ok(missing);
        };
        match result {
            Ok(Some(item)) => missing.push(item),
            Ok(None) => {}
            Err(error) if error.is_cancelled() => {}
            Err(error) => break Err(error.into()),
        }
    };
    result
}

#[derive(Debug, thiserror::Error)]
pub enum NeoRFError {
    #[error("下载已取消")]
    Cancelled,
    #[error(transparent)]
    Join(#[from] tokio::task::JoinError),
}

#[cfg(test)]
fn neorf_clean_unexpected(options: &NeoRFCheckOptions, keep: &[PathBuf]) -> std::io::Result<usize> {
    let root = &options.root;
    if options.instance.is_some() {
        std::fs::create_dir_all(root.join("instances"))?;
    }
    let base = options.base();
    let all_files = neorf_collect_files(&base);

    let mut ignored: Vec<PathBuf> = Vec::new();
    ignored.extend(neorf_collect_files(&root.join("loader")));
    ignored.extend(neorf_collect_files(&root.join("runtime")));
    if let Some(instance) = &options.instance {
        let instance_dir = root.join("instances").join(instance);
        for name in [
            "loader",
            "saves",
            "mods",
            "resourcepacks",
            "shaderpacks",
            "logs",
            "crash-reports",
            "config",
            "screenshots",
            "schematics",
            "natives",
            ".neorf",
        ] {
            let path = instance_dir.join(name);
            if path.exists() {
                ignored.extend(neorf_collect_files(&path));
            }
        }
        for name in ["options.txt", "servers.dat", "launcher_profiles.json"] {
            let path = instance_dir.join(name);
            if path.exists() {
                ignored.push(path);
            }
        }
    }
    for entry in &options.ignored {
        let candidate = base.join(neorf_normalize(entry).trim_start_matches('/'));
        match std::fs::metadata(&candidate) {
            Ok(metadata) if metadata.is_dir() => ignored.extend(neorf_collect_files(&candidate)),
            Ok(_) => ignored.push(candidate),
            Err(_) => {}
        }
    }
    ignored.extend(keep.iter().cloned());
    let ignored_set: HashSet<String> = ignored
        .iter()
        .map(|p| neorf_normalize(&p.display().to_string()))
        .collect();

    let mut deleted = 0;
    for file in all_files {
        if ignored_set.contains(&neorf_normalize(&file.display().to_string())) {
            continue;
        }
        let Ok(metadata) = std::fs::metadata(&file) else {
            continue;
        };
        if metadata.is_dir() {
            if std::fs::remove_dir_all(&file).is_ok() {
                deleted += 1;
            }
            continue;
        }
        if std::fs::remove_file(&file).is_err() {
            continue;
        }
        deleted += 1;
        let mut current = file.parent().map(Path::to_path_buf);
        while let Some(dir) = current {
            if dir == base || dir == *root {
                break;
            }
            let empty = std::fs::read_dir(&dir)
                .map(|mut entries| entries.next().is_none())
                .unwrap_or(false);
            if empty {
                let _ = std::fs::remove_dir(&dir);
            }
            current = dir.parent().map(Path::to_path_buf);
        }
    }
    Ok(deleted)
}

#[cfg(test)]
fn neorf_collect_files(dir: &Path) -> Vec<PathBuf> {
    let mut collected = Vec::new();
    neorf_walk(dir, &mut collected);
    collected
}

#[cfg(test)]
fn neorf_walk(dir: &Path, collected: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let entries: Vec<_> = entries.flatten().collect();
    if entries.is_empty() {
        collected.push(dir.to_path_buf());
        return;
    }
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            neorf_walk(&path, collected);
        } else {
            collected.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(path: PathBuf, sha1: Option<&str>, size: Option<u64>) -> NeoRFDownloadItem {
        NeoRFDownloadItem {
            url: String::new(),
            path,
            sha1: sha1.map(str::to_owned),
            size,
            executable: false,
            label: "test".to_owned(),
            alternates: Vec::new(),
        }
    }

    #[tokio::test]
    async fn classifies_files() {
        let dir = std::env::temp_dir().join("neorf-core-checker-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let good = dir.join("good.txt");
        std::fs::write(&good, b"hello world").unwrap();
        let bad = dir.join("bad.txt");
        std::fs::write(&bad, b"hello world").unwrap();
        let wrong_size = dir.join("size.txt");
        std::fs::write(&wrong_size, b"hello").unwrap();
        let ignored = dir.join("ignored.txt");
        std::fs::write(&ignored, b"hello").unwrap();

        let items = vec![
            item(
                good.clone(),
                Some("2aae6c35c94fcfb415dbe95f408b9ce91ee846ed"),
                Some(11),
            ),
            item(
                bad.clone(),
                Some("0000000000000000000000000000000000000000"),
                Some(11),
            ),
            item(wrong_size.clone(), Some("x"), Some(11)),
            item(ignored.clone(), Some("x"), Some(11)),
            item(dir.join("missing.txt"), None, None),
        ];
        let mut options = NeoRFCheckOptions::new(&dir);
        options.ignored = vec!["ignored.txt".into()];
        let missing = neorf_find_missing(items, &options, Arc::new(|_| {}))
            .await
            .unwrap();
        let paths: Vec<_> = missing.iter().map(|i| i.path.clone()).collect();
        assert_eq!(paths.len(), 3);
        assert!(!paths.contains(&good));
        assert!(!paths.contains(&ignored));
        assert!(paths.contains(&bad));
        assert!(paths.contains(&wrong_size));
    }

    #[tokio::test]
    async fn progress_reports_each_hashed_file_once_and_finishes_at_total() {
        let dir = std::env::temp_dir().join(format!(
            "neorf-core-checker-progress-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let body = b"progress-test-bytes";
        let digest = crate::foundation::hash::neorf_sha1_bytes(body);
        let mut items = Vec::new();
        for index in 0..12 {
            let path = dir.join(format!("file-{index}.jar"));
            std::fs::write(&path, body).unwrap();
            items.push(item(path, Some(&digest), Some(body.len() as u64)));
        }
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let captured = seen.clone();
        let missing = neorf_find_missing_cancellable(
            items,
            &NeoRFCheckOptions::new(&dir),
            Arc::new(move |progress| {
                captured
                    .lock()
                    .unwrap()
                    .push((progress.checked, progress.total));
            }),
            &NeoRFCancelToken::new(),
        )
        .await
        .unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(missing.is_empty());
        let seen = seen.lock().unwrap();
        let mut counts: Vec<usize> = seen.iter().map(|(checked, _)| *checked).collect();
        counts.sort_unstable();
        assert_eq!(counts, (1..=12).collect::<Vec<_>>());
        assert!(seen.iter().all(|(_, total)| *total == 12));
    }

    #[test]
    fn cleans_unexpected_files_but_keeps_user_data_and_ignored_and_bundle() {
        let root = std::env::temp_dir().join("neorf-core-clean-test");
        let _ = std::fs::remove_dir_all(&root);
        let instance = root.join("instances").join("hypixel");
        std::fs::create_dir_all(instance.join("mods")).unwrap();
        std::fs::create_dir_all(instance.join("saves").join("world")).unwrap();
        std::fs::create_dir_all(root.join("runtime")).unwrap();
        let keep = instance.join("mods").join("keep.jar");
        std::fs::write(&keep, b"k").unwrap();
        std::fs::write(instance.join("mods").join("stale.jar"), b"s").unwrap();
        std::fs::write(instance.join("unexpected.tmp"), b"u").unwrap();
        std::fs::write(instance.join("saves").join("world").join("level.dat"), b"w").unwrap();
        std::fs::write(root.join("runtime").join("java"), b"j").unwrap();

        let mut options = NeoRFCheckOptions::new(&root);
        options.instance = Some("hypixel".into());
        options.ignored = vec!["saves".into()];
        neorf_clean_unexpected(&options, std::slice::from_ref(&keep)).unwrap();

        assert!(keep.exists());
        assert!(instance.join("mods").join("stale.jar").exists());
        assert!(!instance.join("unexpected.tmp").exists());
        assert!(
            instance
                .join("saves")
                .join("world")
                .join("level.dat")
                .exists()
        );
        assert!(root.join("runtime").join("java").exists());
    }
}
