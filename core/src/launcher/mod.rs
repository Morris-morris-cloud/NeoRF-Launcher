mod arguments;
pub mod java;
mod natives;

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tokio::process::{Child, Command};

use crate::authenticator::NeoRFAccount;
use crate::checker::{self, NeoRFCheckOptions};
use crate::foundation::cancel::NeoRFCancelToken;
use crate::foundation::events::{NeoRFEvent, NeoRFEventHandler, neorf_noop};
use crate::loader::{self, NeoRFInstallConfig, NeoRFLoaderJson};
use crate::network::{NeoRFDownloader, NeoRFHttpClient};
use crate::resolver::{self, NeoRFGameFiles, NeoRFResolvedVersion, NeoRFResolver};

pub use crate::foundation::options::{
    NeoRFJavaOptions, NeoRFLaunchOptions, NeoRFLoaderKind, NeoRFLoaderOptions, NeoRFMemoryOptions,
    NeoRFScreenOptions, neorf_simplify_path,
};
pub use arguments::{NeoRFArgumentsInput, NeoRFLaunchPlan};
pub use natives::neorf_extract_natives;

#[derive(Debug, thiserror::Error)]
pub enum NeoRFError {
    #[error("下载已取消")]
    Cancelled,
    #[error(transparent)]
    Checker(#[from] checker::NeoRFError),
    #[error(transparent)]
    Network(#[from] crate::network::NeoRFError),
    #[error(transparent)]
    NeoRFResolver(#[from] resolver::NeoRFError),
    #[error(transparent)]
    Loader(#[from] loader::NeoRFError),
    #[error("Loader {0} not found")]
    LoaderNotFound(String),
    #[error(
        "no java executable available: download the mojang runtime or set `java.path` in the launch options"
    )]
    NoJava,
    #[error(transparent)]
    Azul(#[from] crate::providers::azul::NeoRFError),
    #[error("{0}")]
    JavaUnavailable(String),
    #[error("Minecraft main class not found")]
    NoMainClass,
    #[error("{0}")]
    InvalidOptions(String),
    #[error("{0}")]
    Integrity(String),
    #[error("an account is required to launch the game; download and install work without one")]
    AccountRequired,
    #[error("io error on {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to read native archive {path}: {source}")]
    Zip {
        path: String,
        #[source]
        source: zip::result::ZipError,
    },
    #[error("background task failed: {0}")]
    Join(#[from] tokio::task::JoinError),
}

#[derive(Debug, Clone)]
pub struct NeoRFPrepared {
    pub version: NeoRFResolvedVersion,
    pub loader: Option<NeoRFLoaderJson>,
    pub loader_build: Option<String>,
    pub java: PathBuf,
    pub natives_list: bool,
    pub files: NeoRFGameFiles,
}

pub struct NeoRFLaunch {
    http: NeoRFHttpClient,
    options: NeoRFLaunchOptions,
    account: Option<NeoRFAccount>,
    events: NeoRFEventHandler,
    cancel: NeoRFCancelToken,
}

fn neorf_validate_subpath(label: &str, value: &str, allow_empty: bool) -> Result<(), NeoRFError> {
    if value.is_empty() {
        return if allow_empty {
            Ok(())
        } else {
            Err(NeoRFError::InvalidOptions(format!("{label}不能为空")))
        };
    }
    let mut depth = 0usize;
    for component in Path::new(value).components() {
        match component {
            std::path::Component::Normal(_) => depth += 1,
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if depth == 0 {
                    return Err(NeoRFError::InvalidOptions(format!(
                        "{label}不能越出游戏目录"
                    )));
                }
                depth -= 1;
            }
            std::path::Component::RootDir | std::path::Component::Prefix(_) => {
                return Err(NeoRFError::InvalidOptions(format!("{label}必须是相对路径")));
            }
        }
    }
    if depth == 0 && !allow_empty {
        return Err(NeoRFError::InvalidOptions(format!(
            "{label}不能指向游戏根目录"
        )));
    }
    Ok(())
}

fn neorf_validate_options(options: &NeoRFLaunchOptions) -> Result<(), NeoRFError> {
    if let Some(instance) = &options.instance {
        let components: Vec<_> = Path::new(instance).components().collect();
        if components.len() != 1
            || !matches!(components[0], std::path::Component::Normal(_))
            || instance.trim() != instance
        {
            return Err(NeoRFError::InvalidOptions("实例标识不安全".to_owned()));
        }
    }
    neorf_validate_subpath("加载器目录", &options.loader.path, false)?;
    if let Some(mcp) = &options.mcp {
        neorf_validate_subpath("MCP 路径", mcp, false)?;
    }
    Ok(())
}

impl NeoRFLaunch {
    pub fn new(mut options: NeoRFLaunchOptions, account: NeoRFAccount) -> Result<Self, NeoRFError> {
        options.root = neorf_simplify_path(&options.root);
        neorf_validate_options(&options)?;
        if let Some(java) = &options.java.path {
            options.java.path = Some(neorf_simplify_path(java));
        }
        Ok(Self {
            http: NeoRFHttpClient::new()?,
            options,
            account: Some(account),
            events: neorf_noop(),
            cancel: NeoRFCancelToken::new(),
        })
    }

    pub fn without_account(mut options: NeoRFLaunchOptions) -> Result<Self, NeoRFError> {
        options.root = neorf_simplify_path(&options.root);
        neorf_validate_options(&options)?;
        if let Some(java) = &options.java.path {
            options.java.path = Some(neorf_simplify_path(java));
        }
        Ok(Self {
            http: NeoRFHttpClient::new()?,
            options,
            account: None,
            events: neorf_noop(),
            cancel: NeoRFCancelToken::new(),
        })
    }

    pub fn with_account(mut self, account: NeoRFAccount) -> Self {
        self.account = Some(account);
        self
    }

    pub fn with_events(mut self, events: NeoRFEventHandler) -> Self {
        self.events = events;
        self
    }

    pub fn with_cancel(mut self, cancel: NeoRFCancelToken) -> Self {
        self.cancel = cancel;
        self
    }

    pub fn with_http(mut self, http: NeoRFHttpClient) -> Self {
        self.http = http;
        self
    }

    pub fn options(&self) -> &NeoRFLaunchOptions {
        &self.options
    }

    pub fn account(&self) -> Option<&NeoRFAccount> {
        self.account.as_ref()
    }

    fn require_account(&self) -> Result<&NeoRFAccount, NeoRFError> {
        self.account.as_ref().ok_or(NeoRFError::AccountRequired)
    }

    pub async fn run(&self) -> Result<Child, NeoRFError> {
        let prepared = self.prepare().await?;
        let plan = self.plan(&prepared)?;
        self.spawn(&plan)
    }

    pub async fn prepare(&self) -> Result<NeoRFPrepared, NeoRFError> {
        let options = &self.options;
        if self.cancel.is_cancelled() {
            return Err(NeoRFError::Cancelled);
        }
        if options.loader.enable && options.loader.kind.is_none() {
            return Err(NeoRFError::LoaderNotFound("null".to_owned()));
        }

        let mut resolver = NeoRFResolver::new(self.http.clone())
            .with_intel_mac(options.intel_enabled_mac)
            .with_source(options.download_source);
        let version = tokio::select! {
            biased;
            _ = self.cancel.cancelled() => return Err(NeoRFError::Cancelled),
            version = resolver.resolve_version(&options.version) => version?,
        };
        let source = resolver.source();
        let files = tokio::select! {
            biased;
            _ = self.cancel.cancelled() => return Err(NeoRFError::Cancelled),
            files = resolver.resolve_files(&version, options) => files?,
        };

        for content in &files.content {
            if self.cancel.is_cancelled() {
                return Err(NeoRFError::Cancelled);
            }
            neorf_write_content(&content.path, &content.content).await?;
        }

        let check_options = NeoRFCheckOptions {
            root: options.root.clone(),
            instance: options.instance.clone(),
            ignored: options.ignored.clone(),
        };
        let check_events = self.events.clone();
        let missing = checker::neorf_find_missing_cancellable(
            files.downloads.clone(),
            &check_options,
            Arc::new(move |progress| {
                check_events(NeoRFEvent::Check {
                    checked: progress.checked,
                    total: progress.total,
                    element: "Checking files".to_owned(),
                });
            }),
            &self.cancel,
        )
        .await?;

        let downloader =
            NeoRFDownloader::new(self.http.clone(), neorf_effective_concurrency(options))
                .with_rate_limit(source.requests_per_second())
                .with_cancel(self.cancel.clone())
                .with_root(options.root.clone());
        if !missing.is_empty() {
            (self.events)(NeoRFEvent::Prepare("download".to_owned()));
            let events = self.events.clone();
            let tracker = Mutex::new(NeoRFSpeedTracker::new());
            downloader
                .download_all(
                    missing,
                    Arc::new(move |progress| {
                        events(NeoRFEvent::Progress {
                            downloaded: progress.downloaded,
                            total: progress.total,
                            element: progress.label.clone(),
                        });
                        if let Ok(mut tracker) = tracker.lock()
                            && let Some(speed) = tracker.sample(progress.downloaded)
                        {
                            events(NeoRFEvent::Speed(speed));
                            if speed > 0.0 {
                                let remaining = progress.total.saturating_sub(progress.downloaded);
                                events(NeoRFEvent::Estimated(remaining as f64 / speed));
                            }
                        }
                    }),
                )
                .await?;
        }

        let mut java = options
            .java
            .path
            .clone()
            .or_else(|| files.java_executable.clone());
        if java.is_none()
            && let Some(request) = &files.azul
        {
            let platform = crate::foundation::os::NeoRFPlatform::current();
            let arch = crate::foundation::os::neorf_effective_arch(
                platform,
                crate::foundation::os::NeoRFArch::current(),
                options.intel_enabled_mac,
            );
            let install = java::NeoRFAzulInstall {
                http: &self.http,
                root: &options.root,
                platform,
                arch,
                cancel: self.cancel.clone(),
                downloads: downloader.clone(),
            };
            java = Some(tokio::select! {
                biased;
                _ = self.cancel.cancelled() => return Err(NeoRFError::Cancelled),
                result = java::neorf_install_azul(&install, request, &self.events) => result?,
            });
        }
        let java = java.ok_or(NeoRFError::NoJava)?;

        let mut loader = None;
        let mut loader_build = None;
        if options.loader.enable {
            let kind = options
                .loader
                .kind
                .ok_or_else(|| NeoRFError::LoaderNotFound("null".to_owned()))?;
            (self.events)(NeoRFEvent::Prepare("install-loader".to_owned()));
            let version_dir = options.root.join("versions").join(&version.id);
            let config = NeoRFInstallConfig {
                kind,
                minecraft_version: version.id.clone(),
                build: options.loader_build(),
                loader_dir: options.loader_dir(),
                java_path: java.clone(),
                minecraft_jar: version_dir.join(format!("{}.jar", version.id)),
                minecraft_json: version_dir.join(format!("{}.json", version.id)),
                concurrency: neorf_effective_concurrency(options),
                timeout: options.timeout,
                source,
                fallback_sources: options.download_source
                    == crate::loader::NeoRFDownloadSource::Auto,
                downloads: downloader.clone(),
            };
            let installed =
                loader::neorf_install(&self.http, &config, &self.events, &self.cancel).await?;
            loader_build = Some(installed.version);
            loader = Some(installed.json);
        }

        let natives = options.natives_dir(&version.id);
        neorf_extract_natives(&files.natives, &natives, &self.cancel).await?;
        let natives_list = !files.natives.is_empty();

        if resolver::neorf_is_old(&version.json) {
            neorf_copy_legacy_assets(
                &options.root,
                &version.json,
                options.game_dir(),
                &self.cancel,
            )
            .await?;
        }

        (self.events)(NeoRFEvent::Prepare("launch".to_owned()));
        if self.cancel.is_cancelled() {
            return Err(NeoRFError::Cancelled);
        }
        let prepared = NeoRFPrepared {
            version,
            loader,
            loader_build,
            java,
            natives_list,
            files,
        };
        Ok(prepared)
    }

    pub fn plan(&self, prepared: &NeoRFPrepared) -> Result<NeoRFLaunchPlan, NeoRFError> {
        let account = self.require_account()?;
        let input = NeoRFArgumentsInput {
            version: &prepared.version.json,
            loader: prepared.loader.as_ref(),
            account,
            options: &self.options,
            natives_list: prepared.natives_list,
        };
        arguments::neorf_build(&input, prepared.java.clone())
    }

    pub fn preview_plan(&self) -> Result<NeoRFLaunchPlan, NeoRFError> {
        let version_dir = self
            .options
            .root
            .join("versions")
            .join(&self.options.version);
        let marker_path = version_dir.join(".neorf-installed");
        let marker: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(&marker_path)
                .map_err(|source| neorf_io_error(&marker_path, source))?,
        )
        .map_err(|_| NeoRFError::InvalidOptions("安装记录已损坏，请重新安装该版本".to_owned()))?;
        if marker.get("version").and_then(serde_json::Value::as_str)
            != Some(self.options.version.as_str())
        {
            return Err(NeoRFError::InvalidOptions(
                "安装记录与所选版本不一致，请重新安装该版本".to_owned(),
            ));
        }

        let version_path = version_dir.join(format!("{}.json", self.options.version));
        let raw = std::fs::read_to_string(&version_path)
            .map_err(|source| neorf_io_error(&version_path, source))?;
        let mut json: crate::providers::launchermeta::NeoRFVersionJson = serde_json::from_str(&raw)
            .map_err(|_| {
                NeoRFError::InvalidOptions("本地版本信息已损坏，请重新安装该版本".to_owned())
            })?;
        json.libraries = resolver::patches::neorf_apply(
            &json.libraries,
            crate::foundation::os::NeoRFPlatform::current(),
        );
        let version = NeoRFResolvedVersion {
            id: json.id.clone(),
            json,
            raw,
        };

        let mut loader = None;
        let mut loader_build = None;
        if self.options.loader.enable {
            let expected_kind = self
                .options
                .loader
                .kind
                .ok_or_else(|| NeoRFError::LoaderNotFound("null".to_owned()))?
                .name();
            let recorded_kind = marker.get("loaderKind").and_then(serde_json::Value::as_str);
            let recorded_build = marker
                .get("loaderBuild")
                .and_then(serde_json::Value::as_str);
            if recorded_kind != Some(expected_kind)
                || recorded_build != Some(self.options.loader_build().as_str())
            {
                return Err(NeoRFError::InvalidOptions(
                    "已安装的加载器记录与当前选择不一致，请重新安装该版本".to_owned(),
                ));
            }
            let loader_id = marker
                .get("loaderId")
                .and_then(serde_json::Value::as_str)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| {
                    NeoRFError::InvalidOptions(
                        "旧安装记录未固定加载器版本，请启动一次或重新安装后再预览".to_owned(),
                    )
                })?;
            let loader_dir = self.options.loader_dir();
            let loader_path = loader_dir
                .join("versions")
                .join(loader_id)
                .join(format!("{loader_id}.json"));
            let raw = std::fs::read_to_string(&loader_path)
                .map_err(|source| neorf_io_error(&loader_path, source))?;
            let value: serde_json::Value = serde_json::from_str(&raw).map_err(|_| {
                NeoRFError::InvalidOptions("本地加载器信息已损坏，请重新安装该版本".to_owned())
            })?;
            let mut parsed = NeoRFLoaderJson::from_value(value, loader_dir.clone())?;
            parsed.libraries = resolver::patches::neorf_apply(
                &parsed.libraries,
                crate::foundation::os::NeoRFPlatform::current(),
            );
            loader = Some(parsed);
            loader_build = recorded_build.map(str::to_owned);
        }

        let java =
            self.options
                .java
                .path
                .clone()
                .filter(|path| path.is_file())
                .or_else(|| {
                    let component = version
                        .json
                        .java_version
                        .as_ref()
                        .map(|java| java.component.as_str())
                        .unwrap_or("jre-legacy");
                    let candidate =
                        self.options.root.join("runtime").join(component).join(
                            crate::foundation::os::NeoRFPlatform::current().java_executable(),
                        );
                    candidate.is_file().then_some(candidate)
                })
                .unwrap_or_else(|| PathBuf::from(if cfg!(windows) { "javaw.exe" } else { "java" }));
        let prepared = NeoRFPrepared {
            version,
            loader,
            loader_build,
            java,
            natives_list: true,
            files: NeoRFGameFiles::default(),
        };
        self.plan(&prepared)
    }

    pub fn spawn(&self, plan: &NeoRFLaunchPlan) -> Result<Child, NeoRFError> {
        neorf_spawn_with(plan, self.options.detached)
    }

    pub fn spawn_captured(&self, plan: &NeoRFLaunchPlan) -> Result<Child, NeoRFError> {
        std::fs::create_dir_all(&plan.working_dir)
            .map_err(|source| neorf_io_error(&plan.working_dir, source))?;
        let mut command = Command::new(&plan.java);
        command
            .args(&plan.args)
            .current_dir(&plan.working_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if self.options.detached {
            #[cfg(unix)]
            command.process_group(0);
            #[cfg(windows)]
            command.creation_flags(0x0000_0008);
        }
        command
            .spawn()
            .map_err(|source| neorf_io_error(&plan.java, source))
    }

    /// Written only after every game file, runtime part and loader succeeds.
    /// Its presence marks a version as genuinely installed.
    pub fn installed_marker(root: &Path, version_id: &str) -> PathBuf {
        root.join("versions")
            .join(version_id)
            .join(".neorf-installed")
    }

    /// Records a completed installation. Callers must invoke this only after a
    /// successful download/install flow, never after a bare launch preview.
    pub fn mark_installed(&self, prepared: &NeoRFPrepared) -> Result<(), NeoRFError> {
        let path = Self::installed_marker(&self.options.root, &prepared.version.id);
        let enabled_loader = self
            .options
            .loader
            .enable
            .then_some(self.options.loader.kind)
            .flatten();
        let record = serde_json::json!({
            "schemaVersion": 3,
            "version": prepared.version.id,
            "loaderKind": enabled_loader.map(|kind| kind.name()),
            "loaderBuild": if enabled_loader.is_some() {
                prepared
                    .loader_build
                    .clone()
                    .unwrap_or_else(|| self.options.loader_build())
            } else {
                "latest".to_owned()
            },
            "loaderId": if enabled_loader.is_some() {
                prepared.loader.as_ref().and_then(|loader| loader.id.clone())
            } else {
                None
            },
        });
        let text = serde_json::to_string_pretty(&record).unwrap_or_else(|_| "{}".to_owned());
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| neorf_io_error(parent, source))?;
        }
        let temporary = path.with_file_name(format!(".neorf-installed.{}.tmp", std::process::id()));
        let mut file = std::fs::File::create(&temporary)
            .map_err(|source| neorf_io_error(&temporary, source))?;
        std::io::Write::write_all(&mut file, text.as_bytes())
            .map_err(|source| neorf_io_error(&temporary, source))?;
        file.sync_all()
            .map_err(|source| neorf_io_error(&temporary, source))?;
        drop(file);
        std::fs::rename(&temporary, &path).map_err(|source| neorf_io_error(&path, source))?;
        Ok(())
    }

    pub fn secrets(&self) -> Vec<String> {
        let Some(account) = self.account.as_ref() else {
            return Vec::new();
        };
        let mut secrets = vec![
            account.access_token.clone(),
            account.client_token.clone(),
            account.uuid.clone(),
        ];
        if let Some(xuid) = account.xuid() {
            secrets.push(xuid.to_owned());
        }
        secrets.retain(|s| !s.is_empty());
        secrets
    }
}

struct NeoRFSpeedTracker {
    started: Instant,
    last_at: Instant,
    last_bytes: u64,
    samples: Vec<f64>,
}

impl NeoRFSpeedTracker {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            started: now,
            last_at: now,
            last_bytes: 0,
            samples: Vec::new(),
        }
    }

    fn sample(&mut self, downloaded: u64) -> Option<f64> {
        let elapsed = self.last_at.elapsed().as_secs_f64();
        if elapsed < 0.5 {
            return None;
        }
        let chunk = downloaded.saturating_sub(self.last_bytes) as f64;
        if self.samples.len() >= 5 {
            self.samples.remove(0);
        }
        self.samples.push(chunk / elapsed);
        self.last_at = Instant::now();
        self.last_bytes = downloaded;
        let _ = self.started;
        Some(self.samples.iter().sum::<f64>() / self.samples.len() as f64)
    }
}

pub fn neorf_natives_dir(root: &Path, version_id: &str) -> PathBuf {
    root.join("versions").join(version_id).join("natives")
}

pub fn neorf_effective_concurrency(options: &NeoRFLaunchOptions) -> usize {
    options
        .concurrency()
        .min(options.download_source.max_concurrency())
}

pub fn neorf_spawn_with(plan: &NeoRFLaunchPlan, detached: bool) -> Result<Child, NeoRFError> {
    std::fs::create_dir_all(&plan.working_dir)
        .map_err(|source| neorf_io_error(&plan.working_dir, source))?;
    let mut command = Command::new(&plan.java);
    command
        .args(&plan.args)
        .current_dir(&plan.working_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    if detached {
        #[cfg(unix)]
        command.process_group(0);
        #[cfg(windows)]
        command.creation_flags(0x0000_0008);
    }
    command
        .spawn()
        .map_err(|source| neorf_io_error(&plan.java, source))
}

async fn neorf_write_content(path: &Path, content: &str) -> Result<(), NeoRFError> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|source| neorf_io_error(parent, source))?;
    }
    tokio::fs::write(path, content)
        .await
        .map_err(|source| neorf_io_error(path, source))
}

async fn neorf_copy_legacy_assets(
    root: &Path,
    version: &crate::providers::launchermeta::NeoRFVersionJson,
    game_dir: PathBuf,
    cancel: &NeoRFCancelToken,
) -> Result<(), NeoRFError> {
    let Some(assets) = &version.assets else {
        return Ok(());
    };
    let index_path = root
        .join("assets")
        .join("indexes")
        .join(format!("{assets}.json"));
    let Ok(raw) = tokio::fs::read_to_string(&index_path).await else {
        return Ok(());
    };
    let index: crate::providers::launchermeta::NeoRFAssetIndex = match serde_json::from_str(&raw) {
        Ok(index) => index,
        Err(_) => return Ok(()),
    };
    let objects = root.join("assets").join("objects");
    let target_root = game_dir.join("resources");
    for (name, object) in index.objects {
        if cancel.is_cancelled() {
            return Err(NeoRFError::Cancelled);
        }
        let target = target_root.join(&name);
        if tokio::fs::metadata(&target).await.is_ok() {
            continue;
        }
        if let Some(parent) = target.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|source| neorf_io_error(parent, source))?;
        }
        let source = objects.join(&object.hash[..2]).join(&object.hash);
        tokio::fs::copy(&source, &target)
            .await
            .map_err(|source| neorf_io_error(&target, source))?;
    }
    Ok(())
}

fn neorf_io_error(path: &Path, source: std::io::Error) -> NeoRFError {
    NeoRFError::Io {
        path: path.display().to_string(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authenticator::NeoRFYggdrasil;
    use std::collections::BTreeMap;

    fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut files = BTreeMap::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(dir) = pending.pop() {
            for entry in std::fs::read_dir(dir).unwrap() {
                let entry = entry.unwrap();
                if entry.file_type().unwrap().is_dir() {
                    pending.push(entry.path());
                } else {
                    files.insert(entry.path(), std::fs::read(entry.path()).unwrap());
                }
            }
        }
        files
    }

    #[test]
    fn preview_plan_reads_an_installed_version_without_writing_files() {
        let root = std::env::temp_dir().join(format!("neorf-core-preview-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let version_dir = root.join("versions").join("1.20.1");
        std::fs::create_dir_all(&version_dir).unwrap();
        std::fs::write(
            version_dir.join("1.20.1.json"),
            r#"{"id":"1.20.1","type":"release","mainClass":"net.minecraft.client.main.Main","downloads":{},"libraries":[],"arguments":{"game":["--accessToken","${auth_access_token}"],"jvm":["-cp","${classpath}"]}}"#,
        )
        .unwrap();
        std::fs::write(
            version_dir.join(".neorf-installed"),
            r#"{"schemaVersion":3,"version":"1.20.1","loaderKind":null,"loaderBuild":"latest","loaderId":null}"#,
        )
        .unwrap();
        let mut options = NeoRFLaunchOptions::new(&root, "1.20.1");
        options.verify = true;
        let account = NeoRFYggdrasil::offline("PreviewUser");
        let secret = account.access_token.clone();
        let launch = NeoRFLaunch::new(options, account).unwrap();
        let before = snapshot(&root);
        let plan = launch.preview_plan().unwrap();
        let after = snapshot(&root);
        assert_eq!(before, after);
        assert!(plan.args.iter().any(|arg| arg == &secret));
        assert!(plan.args.iter().any(|arg| arg == "--accessToken"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn launch_options_reject_escaping_instance_and_loader_paths() {
        let mut options = NeoRFLaunchOptions::new("/root", "1.20.1");
        options.instance = Some("../outside".to_owned());
        assert!(matches!(
            NeoRFLaunch::without_account(options),
            Err(NeoRFError::InvalidOptions(_))
        ));
        let mut options = NeoRFLaunchOptions::new("/root", "1.20.1");
        options.loader.path = "../../outside".to_owned();
        assert!(matches!(
            NeoRFLaunch::without_account(options),
            Err(NeoRFError::InvalidOptions(_))
        ));
    }
}
