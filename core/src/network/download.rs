use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};

use reqwest::header::{
    ACCEPT_ENCODING, CONTENT_ENCODING, CONTENT_LENGTH, CONTENT_RANGE, ETAG, IF_RANGE,
    LAST_MODIFIED, RANGE,
};
use serde::{Deserialize, Serialize};
use tokio::fs::OpenOptions;
use tokio::io::AsyncWriteExt;
use tokio::sync::{Mutex as AsyncMutex, Semaphore};
use tokio::task::JoinSet;

use crate::foundation::cancel::NeoRFCancelToken;

use super::{NeoRFError, NeoRFHttpClient};

const NEORF_CANDIDATE_ATTEMPTS: u32 = 4;
const NEORF_MAX_TOTAL_ATTEMPTS: u32 = 12;
const NEORF_RATE_LIMIT_COOLDOWN: Duration = Duration::from_secs(30);
const NEORF_MAX_RETRY_AFTER: Duration = Duration::from_secs(60);
const NEORF_PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
const NEORF_CHECKPOINT_BYTES: u64 = 1024 * 1024;
const NEORF_CHECKPOINT_INTERVAL: Duration = Duration::from_millis(250);
const NEORF_STAGING_DIR: &str = ".neorf-parts";
const NEORF_STATE_VERSION: u32 = 1;

#[derive(Debug, Clone)]
pub struct NeoRFRateLimiter {
    inner: Arc<Mutex<NeoRFRateState>>,
    per_second: u32,
}

#[derive(Debug)]
struct NeoRFRateState {
    tokens: f64,
    last_refill: Instant,
}

impl NeoRFRateLimiter {
    pub fn new(per_second: u32) -> Self {
        Self {
            inner: Arc::new(Mutex::new(NeoRFRateState {
                tokens: per_second as f64,
                last_refill: Instant::now(),
            })),
            per_second,
        }
    }

    pub fn unlimited() -> Self {
        Self::new(0)
    }

    pub async fn acquire(&self) {
        if self.per_second == 0 {
            return;
        }
        loop {
            let wait = {
                let Ok(mut state) = self.inner.lock() else {
                    return;
                };
                let now = Instant::now();
                let elapsed = now.duration_since(state.last_refill).as_secs_f64();
                state.last_refill = now;
                state.tokens =
                    (state.tokens + elapsed * self.per_second as f64).min(self.per_second as f64);
                if state.tokens >= 1.0 {
                    state.tokens -= 1.0;
                    return;
                }
                let deficit = 1.0 - state.tokens;
                Duration::from_secs_f64(deficit / self.per_second as f64)
            };
            tokio::time::sleep(wait).await;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeoRFDownloadItem {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub executable: bool,
    pub label: String,
    pub alternates: Vec<String>,
}

impl NeoRFDownloadItem {
    pub fn all_urls(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.url).chain(self.alternates.iter())
    }
}

#[derive(Debug, Clone)]
pub struct NeoRFProgress {
    pub downloaded: u64,
    pub total: u64,
    pub files_done: usize,
    pub files_total: usize,
    pub label: String,
}

struct NeoRFProgressEmitter {
    on_progress: NeoRFProgressHandler,
    last_emit: Mutex<Instant>,
}

impl NeoRFProgressEmitter {
    fn new(on_progress: NeoRFProgressHandler) -> Self {
        Self {
            on_progress,
            last_emit: Mutex::new(Instant::now() - NEORF_PROGRESS_INTERVAL),
        }
    }

    fn progress(&self, counters: &NeoRFCounters, label: &str, force: bool) {
        let now = Instant::now();
        let due = {
            let Ok(mut last) = self.last_emit.lock() else {
                return;
            };
            if !force && now.duration_since(*last) < NEORF_PROGRESS_INTERVAL {
                false
            } else {
                *last = now;
                true
            }
        };
        if due {
            (self.on_progress)(&counters.snapshot(label));
        }
    }
}

pub type NeoRFProgressHandler = Arc<dyn Fn(&NeoRFProgress) + Send + Sync>;

#[derive(Debug, Default)]
struct NeoRFHostHealth {
    cooldown_until: Mutex<HashMap<String, Instant>>,
}

impl NeoRFHostHealth {
    fn key(url: &str) -> String {
        reqwest::Url::parse(url)
            .map(|url| url.origin().ascii_serialization())
            .unwrap_or_else(|_| url.to_owned())
    }

    fn cooling_for(&self, url: &str) -> Option<Duration> {
        let now = Instant::now();
        let key = Self::key(url);
        let Ok(mut cooldown) = self.cooldown_until.lock() else {
            return None;
        };
        let until = *cooldown.get(&key)?;
        if until <= now {
            cooldown.remove(&key);
            None
        } else {
            Some(until - now)
        }
    }

    fn cool(&self, url: &str, duration: Duration) {
        let Ok(mut cooldown) = self.cooldown_until.lock() else {
            return;
        };
        let until = Instant::now() + duration;
        cooldown
            .entry(Self::key(url))
            .and_modify(|current| *current = (*current).max(until))
            .or_insert(until);
    }

    fn shortest_cooldown(&self, urls: &[String]) -> Option<Duration> {
        urls.iter().filter_map(|url| self.cooling_for(url)).min()
    }
}

fn neorf_shared_host_health() -> Arc<NeoRFHostHealth> {
    static NEORF_HEALTH: OnceLock<Arc<NeoRFHostHealth>> = OnceLock::new();
    NEORF_HEALTH
        .get_or_init(|| Arc::new(NeoRFHostHealth::default()))
        .clone()
}

#[derive(Debug, Clone)]
pub struct NeoRFDownloader {
    http: NeoRFHttpClient,
    concurrency: usize,
    limiter: NeoRFRateLimiter,
    cancel: NeoRFCancelToken,
    health: Arc<NeoRFHostHealth>,
    root: Option<PathBuf>,
}

struct NeoRFCounters {
    downloaded: AtomicU64,
    total: AtomicU64,
    files_done: AtomicUsize,
    files_total: usize,
}

impl NeoRFCounters {
    fn snapshot(&self, label: &str) -> NeoRFProgress {
        NeoRFProgress {
            downloaded: self.downloaded.load(Ordering::Relaxed),
            total: self.total.load(Ordering::Relaxed),
            files_done: self.files_done.load(Ordering::Relaxed),
            files_total: self.files_total,
            label: label.to_owned(),
        }
    }
}

trait NeoRFSink: Sync {
    fn bytes(&self, count: u64);
    fn size(&self, total: u64);
}

struct NeoRFAttemptSink<'a> {
    counters: &'a NeoRFCounters,
    item: &'a NeoRFDownloadItem,
    emitter: &'a NeoRFProgressEmitter,
    announced: AtomicU64,
    transferred: AtomicU64,
}

impl<'a> NeoRFAttemptSink<'a> {
    fn new(
        counters: &'a NeoRFCounters,
        item: &'a NeoRFDownloadItem,
        emitter: &'a NeoRFProgressEmitter,
        prefix: u64,
        unknown_total: Option<u64>,
    ) -> Self {
        if prefix > 0 {
            counters.downloaded.fetch_add(prefix, Ordering::Relaxed);
        }
        let announced = unknown_total.filter(|_| item.size.is_none()).unwrap_or(0);
        if announced > 0 {
            counters.total.fetch_add(announced, Ordering::Relaxed);
        }
        Self {
            counters,
            item,
            emitter,
            announced: AtomicU64::new(announced),
            transferred: AtomicU64::new(prefix),
        }
    }

    fn drop_prefix(&self, prefix: u64, unknown_total: Option<u64>) {
        if prefix > 0 {
            self.transferred.fetch_sub(prefix, Ordering::Relaxed);
            self.counters
                .downloaded
                .fetch_sub(prefix, Ordering::Relaxed);
        }
        let announced = unknown_total
            .filter(|_| self.item.size.is_none())
            .unwrap_or(0);
        if announced > 0 {
            self.announced.fetch_sub(announced, Ordering::Relaxed);
            self.counters.total.fetch_sub(announced, Ordering::Relaxed);
        }
    }
}

impl NeoRFSink for NeoRFAttemptSink<'_> {
    fn bytes(&self, count: u64) {
        self.transferred.fetch_add(count, Ordering::Relaxed);
        self.counters.downloaded.fetch_add(count, Ordering::Relaxed);
        self.emitter
            .progress(self.counters, &self.item.label, false);
    }

    fn size(&self, total: u64) {
        if self.item.size.is_none() {
            self.counters.total.fetch_add(total, Ordering::Relaxed);
            self.announced.fetch_add(total, Ordering::Relaxed);
        }
    }
}

fn neorf_lock_key(path: &Path) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    #[cfg(windows)]
    return PathBuf::from(absolute.to_string_lossy().to_lowercase());
    #[cfg(not(windows))]
    absolute
}

fn neorf_target_lock(path: &Path) -> Arc<AsyncMutex<()>> {
    static NEORF_LOCKS: OnceLock<Mutex<HashMap<PathBuf, Weak<AsyncMutex<()>>>>> = OnceLock::new();
    let map = NEORF_LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let key = neorf_lock_key(path);
    let Ok(mut locks) = map.lock() else {
        return Arc::new(AsyncMutex::new(()));
    };
    if locks.len() > 2048 {
        locks.retain(|_, value| value.strong_count() > 0);
    }
    if let Some(existing) = locks.get(&key).and_then(Weak::upgrade) {
        return existing;
    }
    let lock = Arc::new(AsyncMutex::new(()));
    locks.insert(key, Arc::downgrade(&lock));
    lock
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NeoRFResumeState {
    version: u32,
    url: String,
    sha1: Option<String>,
    size: Option<u64>,
    etag: Option<String>,
    last_modified: Option<String>,
    total: u64,
    written: u64,
}

impl NeoRFResumeState {
    fn validator(&self) -> Option<&str> {
        self.etag
            .as_deref()
            .or(self.last_modified.as_deref())
            .filter(|value| !value.is_empty())
    }
}

#[derive(Debug, Clone)]
struct NeoRFStaging {
    dir: PathBuf,
    part: PathBuf,
    state: PathBuf,
    state_tmp: PathBuf,
}

fn neorf_staging_for(target: &Path) -> Result<NeoRFStaging, NeoRFError> {
    let parent = target.parent().ok_or_else(|| NeoRFError::Invalid {
        message: format!("download target has no parent: {}", target.display()),
    })?;
    let key = crate::foundation::hash::neorf_sha1_bytes(
        neorf_lock_key(target).as_os_str().as_encoded_bytes(),
    );
    let dir = parent.join(NEORF_STAGING_DIR);
    Ok(NeoRFStaging {
        part: dir.join(format!("{key}.part")),
        state: dir.join(format!("{key}.json")),
        state_tmp: dir.join(format!("{key}.json.tmp")),
        dir,
    })
}

fn neorf_normalized_sha1(value: Option<&str>) -> Option<String> {
    value.map(|value| value.trim().to_ascii_lowercase())
}

fn neorf_valid_sha1(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn neorf_validate_item(item: &NeoRFDownloadItem) -> Result<(), NeoRFError> {
    if let Some(sha1) = item.sha1.as_deref()
        && !neorf_valid_sha1(sha1.trim())
    {
        return Err(NeoRFError::Invalid {
            message: format!("invalid SHA-1 for {}", item.path.display()),
        });
    }
    if item.url.trim().is_empty() && item.alternates.is_empty() {
        return Err(NeoRFError::Invalid {
            message: format!("download has no URL for {}", item.path.display()),
        });
    }
    Ok(())
}

fn neorf_read_resume(staging: &NeoRFStaging, item: &NeoRFDownloadItem) -> Option<NeoRFResumeState> {
    let bytes = std::fs::read(&staging.state).ok()?;
    let state: NeoRFResumeState = serde_json::from_slice(&bytes).ok()?;
    if state.version != NEORF_STATE_VERSION
        || state.total == 0
        || state.written == 0
        || state.written > state.total
        || state.validator().is_none()
        || state.sha1 != neorf_normalized_sha1(item.sha1.as_deref())
        || state.size != item.size
    {
        return None;
    }
    let length = std::fs::metadata(&staging.part).ok()?.len();
    if length < state.written {
        return None;
    }
    if length != state.written {
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(&staging.part)
            .ok()?;
        file.set_len(state.written).ok()?;
    }
    Some(state)
}

fn neorf_save_resume(staging: &NeoRFStaging, state: &NeoRFResumeState) -> bool {
    let Ok(bytes) = serde_json::to_vec(state) else {
        return false;
    };
    if std::fs::write(&staging.state_tmp, bytes).is_err() {
        return false;
    }
    std::fs::rename(&staging.state_tmp, &staging.state).is_ok()
}

async fn neorf_discard_staging(staging: &NeoRFStaging) {
    let _ = tokio::fs::remove_file(&staging.part).await;
    let _ = tokio::fs::remove_file(&staging.state).await;
    let _ = tokio::fs::remove_file(&staging.state_tmp).await;
    let _ = tokio::fs::remove_dir(&staging.dir).await;
}

fn neorf_header_value(
    response: &reqwest::Response,
    name: reqwest::header::HeaderName,
) -> Option<&str> {
    response
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn neorf_strong_etag(value: Option<&str>) -> Option<String> {
    let value = value?.trim();
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        Some(value.to_owned())
    } else {
        None
    }
}

fn neorf_identity_encoding(response: &reqwest::Response) -> bool {
    match neorf_header_value(response, CONTENT_ENCODING) {
        None => true,
        Some(value) => value
            .split(',')
            .all(|part| part.trim().eq_ignore_ascii_case("identity")),
    }
}

fn neorf_parse_content_range(value: &str) -> Option<(u64, u64, u64)> {
    let rest = value.strip_prefix("bytes ")?;
    let (range, total) = rest.split_once('/')?;
    if total == "*" {
        return None;
    }
    let (start, end) = range.split_once('-')?;
    let start = start.parse().ok()?;
    let end = end.parse().ok()?;
    let total = total.parse().ok()?;
    if end < start || end >= total {
        return None;
    }
    Some((start, end, total))
}

fn neorf_retry_after(response: &reqwest::Response) -> Option<Duration> {
    let value = neorf_header_value(response, reqwest::header::RETRY_AFTER)?;
    let seconds = value.parse::<u64>().ok()?;
    Some(Duration::from_secs(seconds).min(NEORF_MAX_RETRY_AFTER))
}

fn neorf_backoff(attempt: u32) -> Duration {
    let exponent = attempt.saturating_sub(1).min(4);
    let base = 300u64.saturating_mul(1u64 << exponent).min(5_000);
    let bits = rand::random::<u64>();
    let jitter = if base == 0 { 0 } else { bits % (base / 2 + 1) };
    Duration::from_millis(base + jitter)
}

struct NeoRFAttemptFailure {
    error: NeoRFError,
    retryable: bool,
    reset: bool,
    status: Option<u16>,
    retry_after: Option<Duration>,
}

impl NeoRFAttemptFailure {
    fn cancelled() -> Self {
        Self {
            error: NeoRFError::Cancelled,
            retryable: false,
            reset: true,
            status: None,
            retry_after: None,
        }
    }

    fn transport(error: reqwest::Error) -> Self {
        Self {
            error: error.into(),
            retryable: true,
            reset: false,
            status: None,
            retry_after: None,
        }
    }

    fn io(path: &Path, source: std::io::Error) -> Self {
        Self {
            error: NeoRFError::Io {
                path: path.display().to_string(),
                source,
            },
            retryable: false,
            reset: true,
            status: None,
            retry_after: None,
        }
    }

    fn integrity(url: &str, message: impl Into<String>, reset: bool, retryable: bool) -> Self {
        Self {
            error: NeoRFError::Integrity {
                url: url.to_owned(),
                message: message.into(),
            },
            retryable,
            reset,
            status: None,
            retry_after: None,
        }
    }
}

impl NeoRFDownloader {
    pub fn new(http: NeoRFHttpClient, concurrency: usize) -> Self {
        Self {
            http,
            concurrency: concurrency.clamp(1, 64),
            limiter: NeoRFRateLimiter::unlimited(),
            cancel: NeoRFCancelToken::new(),
            health: neorf_shared_host_health(),
            root: None,
        }
    }

    pub fn with_cancel(mut self, cancel: NeoRFCancelToken) -> Self {
        self.cancel = cancel;
        self
    }

    pub fn with_rate_limit(mut self, per_second: u32) -> Self {
        self.limiter = NeoRFRateLimiter::new(per_second);
        self
    }

    pub fn with_root(mut self, root: PathBuf) -> Self {
        self.root = Some(root);
        self
    }

    pub async fn download_all(
        &self,
        items: Vec<NeoRFDownloadItem>,
        on_progress: NeoRFProgressHandler,
    ) -> Result<(), NeoRFError> {
        let failures = self.run(items, on_progress).await?;
        match failures.into_iter().next() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    pub async fn download_all_lenient(
        &self,
        items: Vec<NeoRFDownloadItem>,
        on_progress: NeoRFProgressHandler,
    ) -> Result<Vec<NeoRFError>, NeoRFError> {
        self.run(items, on_progress).await
    }

    async fn run(
        &self,
        items: Vec<NeoRFDownloadItem>,
        on_progress: NeoRFProgressHandler,
    ) -> Result<Vec<NeoRFError>, NeoRFError> {
        if items.is_empty() {
            return Ok(Vec::new());
        }
        let mut items = items;
        items.sort_by(|a, b| b.size.unwrap_or(u64::MAX).cmp(&a.size.unwrap_or(u64::MAX)));
        let counters = Arc::new(NeoRFCounters {
            downloaded: AtomicU64::new(0),
            total: AtomicU64::new(items.iter().filter_map(|i| i.size).sum()),
            files_done: AtomicUsize::new(0),
            files_total: items.len(),
        });
        let semaphore = Arc::new(Semaphore::new(self.concurrency));
        let emitter = Arc::new(NeoRFProgressEmitter::new(on_progress));
        let mut tasks = JoinSet::new();
        let cancel = self.cancel.clone();
        let mut stopped = false;

        for item in items {
            if cancel.is_cancelled() {
                stopped = true;
                break;
            }
            let permit = tokio::select! {
                biased;
                _ = cancel.cancelled() => { stopped = true; break; }
                permit = semaphore.clone().acquire_owned() => permit.expect("semaphore closed"),
            };
            let downloader = self.clone();
            let counters = counters.clone();
            let emitter = emitter.clone();
            let label = item.label.clone();
            tasks.spawn(async move {
                let _permit = permit;
                let result = downloader.download_item(&item, &counters, &emitter).await;
                counters.files_done.fetch_add(1, Ordering::Relaxed);
                emitter.progress(&counters, &label, false);
                result
            });
        }

        let mut failures = Vec::new();
        while let Some(joined) = tasks.join_next().await {
            match joined {
                Ok(Ok(())) => {}
                Ok(Err(NeoRFError::Cancelled)) => stopped = true,
                Ok(Err(error)) => failures.push(error),
                Err(error) => return Err(NeoRFError::Join(error)),
            }
        }
        if stopped || cancel.is_cancelled() {
            return Err(NeoRFError::Cancelled);
        }
        if failures.is_empty() {
            emitter.progress(&counters, "完成", true);
        }
        Ok(failures)
    }

    pub async fn download_file(&self, item: &NeoRFDownloadItem) -> Result<u64, NeoRFError> {
        let progress: NeoRFProgressHandler = Arc::new(|_| {});
        self.download_all(vec![item.clone()], progress).await?;
        let metadata = tokio::fs::metadata(&item.path)
            .await
            .map_err(|source| NeoRFError::Io {
                path: item.path.display().to_string(),
                source,
            })?;
        Ok(metadata.len())
    }

    async fn download_item(
        &self,
        item: &NeoRFDownloadItem,
        counters: &Arc<NeoRFCounters>,
        emitter: &Arc<NeoRFProgressEmitter>,
    ) -> Result<(), NeoRFError> {
        neorf_validate_item(item)?;
        self.validate_target(&item.path)?;
        let lock = neorf_target_lock(&item.path);
        let _guard = lock.lock().await;
        if self.cancel.is_cancelled() {
            return Err(NeoRFError::Cancelled);
        }
        let staging = neorf_staging_for(&item.path)?;
        if self.existing_is_valid(item).await {
            neorf_discard_staging(&staging).await;
            self.record_reused(item, counters, emitter).await;
            return Ok(());
        }
        if self.copy_from_cache(item).await {
            self.record_reused(item, counters, emitter).await;
            return Ok(());
        }
        if let Some(parent) = staging.dir.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|source| NeoRFError::Io {
                    path: parent.display().to_string(),
                    source,
                })?;
        }
        let result = self
            .download_with_retry(item, &staging, counters, emitter)
            .await;
        if result.is_ok() {
            self.store_cache(item).await;
        }
        result
    }

    fn validate_target(&self, target: &Path) -> Result<(), NeoRFError> {
        if target
            .components()
            .any(|part| matches!(part, Component::ParentDir))
        {
            return Err(NeoRFError::Invalid {
                message: format!(
                    "download target escapes its directory: {}",
                    target.display()
                ),
            });
        }
        let Some(root) = &self.root else {
            return Ok(());
        };
        let root_abs = std::path::absolute(root).unwrap_or_else(|_| root.clone());
        let target_abs = std::path::absolute(target).map_err(|source| NeoRFError::Io {
            path: target.display().to_string(),
            source,
        })?;
        if !target_abs.starts_with(&root_abs) {
            return Err(NeoRFError::Invalid {
                message: format!(
                    "download target is outside the game directory: {}",
                    target.display()
                ),
            });
        }
        if let Ok(metadata) = std::fs::symlink_metadata(&target_abs)
            && metadata.file_type().is_symlink()
        {
            return Err(NeoRFError::Invalid {
                message: format!("download target is a symbolic link: {}", target.display()),
            });
        }
        let root_canonical = std::fs::canonicalize(&root_abs).unwrap_or(root_abs);
        let mut ancestor = target_abs.parent();
        while let Some(path) = ancestor {
            if path.exists() {
                let canonical = std::fs::canonicalize(path).map_err(|source| NeoRFError::Io {
                    path: path.display().to_string(),
                    source,
                })?;
                if !canonical.starts_with(&root_canonical) {
                    return Err(NeoRFError::Invalid {
                        message: format!(
                            "download target resolves outside the game directory: {}",
                            target.display()
                        ),
                    });
                }
                break;
            }
            ancestor = path.parent();
        }
        Ok(())
    }

    async fn existing_is_valid(&self, item: &NeoRFDownloadItem) -> bool {
        if item.sha1.is_none() {
            return false;
        }
        neorf_verify_file(&item.path, item).await.is_ok()
    }

    async fn record_reused(
        &self,
        item: &NeoRFDownloadItem,
        counters: &NeoRFCounters,
        emitter: &NeoRFProgressEmitter,
    ) {
        let Ok(metadata) = tokio::fs::metadata(&item.path).await else {
            return;
        };
        let bytes = item.size.unwrap_or(metadata.len());
        if item.size.is_none() {
            counters.total.fetch_add(bytes, Ordering::Relaxed);
        }
        counters.downloaded.fetch_add(bytes, Ordering::Relaxed);
        emitter.progress(counters, &item.label, false);
    }

    fn cache_path(&self, item: &NeoRFDownloadItem) -> Option<PathBuf> {
        let root = self.root.as_ref()?;
        let sha1 = neorf_normalized_sha1(item.sha1.as_deref())?;
        if !neorf_valid_sha1(&sha1) {
            return None;
        }
        let cache = root.join(".neorf").join("cache").join("sha1");
        Some(cache.join(&sha1[..2]).join(sha1))
    }

    async fn copy_from_cache(&self, item: &NeoRFDownloadItem) -> bool {
        let Some(cache) = self.cache_path(item) else {
            return false;
        };
        if !tokio::fs::metadata(&cache)
            .await
            .is_ok_and(|meta| meta.is_file())
        {
            return false;
        }
        if neorf_verify_file(&cache, item).await.is_err() {
            let _ = tokio::fs::remove_file(&cache).await;
            return false;
        }
        let Ok(staging) = neorf_staging_for(&item.path) else {
            return false;
        };
        if tokio::fs::create_dir_all(&staging.dir).await.is_err() {
            return false;
        }
        let _ = tokio::fs::remove_file(&staging.state).await;
        if tokio::fs::copy(&cache, &staging.part).await.is_err() {
            let _ = tokio::fs::remove_file(&staging.part).await;
            return false;
        }
        if neorf_verify_file(&staging.part, item).await.is_err() {
            let _ = tokio::fs::remove_file(&staging.part).await;
            return false;
        }
        if self.publish(&staging, item).await.is_err() {
            let _ = tokio::fs::remove_file(&staging.part).await;
            return false;
        }
        true
    }

    async fn store_cache(&self, item: &NeoRFDownloadItem) {
        let Some(cache) = self.cache_path(item) else {
            return;
        };
        let Some(parent) = cache.parent() else {
            return;
        };
        if tokio::fs::create_dir_all(parent).await.is_err() {
            return;
        }
        if tokio::fs::metadata(&cache).await.is_ok() {
            return;
        }
        let temporary = cache.with_extension(format!("{}.tmp", std::process::id()));
        let _ = tokio::fs::remove_file(&temporary).await;
        if tokio::fs::hard_link(&item.path, &temporary).await.is_err()
            && tokio::fs::copy(&item.path, &temporary).await.is_err()
        {
            let _ = tokio::fs::remove_file(&temporary).await;
            return;
        }
        if tokio::fs::rename(&temporary, &cache).await.is_err() {
            let _ = tokio::fs::remove_file(&temporary).await;
        }
    }

    async fn download_with_retry(
        &self,
        item: &NeoRFDownloadItem,
        staging: &NeoRFStaging,
        counters: &Arc<NeoRFCounters>,
        emitter: &Arc<NeoRFProgressEmitter>,
    ) -> Result<(), NeoRFError> {
        let mut candidates = Vec::new();
        for url in item.all_urls() {
            if !candidates.contains(url) {
                candidates.push(url.clone());
            }
        }
        if let Some(state) = neorf_read_resume(staging, item)
            && let Some(position) = candidates.iter().position(|url| url == &state.url)
        {
            candidates.rotate_left(position);
        }
        let limit = (candidates.len() as u32)
            .saturating_mul(NEORF_CANDIDATE_ATTEMPTS)
            .min(NEORF_MAX_TOTAL_ATTEMPTS);
        let mut attempts = vec![0u32; candidates.len()];
        let mut made = 0u32;
        let mut current = 0usize;
        let mut last_error: Option<NeoRFError> = None;
        let mut last_url = item.url.clone();

        while made < limit {
            if self.cancel.is_cancelled() {
                neorf_discard_staging(staging).await;
                return Err(NeoRFError::Cancelled);
            }
            if let Some(cooldown) = self.health.cooling_for(&candidates[current]) {
                if let Some(next) = neorf_next_ready(&candidates, &attempts, current, &self.health)
                {
                    if next != current {
                        neorf_discard_staging(staging).await;
                        current = next;
                    }
                    continue;
                }
                if let Some(wait) = self.health.shortest_cooldown(&candidates) {
                    tokio::select! {
                        biased;
                        _ = self.cancel.cancelled() => { neorf_discard_staging(staging).await; return Err(NeoRFError::Cancelled); }
                        _ = tokio::time::sleep(wait.min(cooldown).min(NEORF_RATE_LIMIT_COOLDOWN)) => {}
                    }
                }
            }
            if attempts[current] >= NEORF_CANDIDATE_ATTEMPTS {
                match neorf_next_ready(&candidates, &attempts, current, &self.health) {
                    Some(next) => {
                        neorf_discard_staging(staging).await;
                        current = next;
                        continue;
                    }
                    None => break,
                }
            }
            let url = candidates[current].clone();
            last_url = url.clone();
            attempts[current] += 1;
            made += 1;
            let resume = neorf_read_resume(staging, item).filter(|state| state.url == url);
            let prefix = resume.as_ref().map(|state| state.written).unwrap_or(0);
            let unknown_total = resume.as_ref().map(|state| state.total);
            let sink = NeoRFAttemptSink::new(counters, item, emitter, prefix, unknown_total);
            let attempt = self.download_once(item, &url, staging, resume, &sink).await;
            let transferred = sink.transferred.load(Ordering::Relaxed);
            let announced = sink.announced.load(Ordering::Relaxed);
            match attempt {
                Ok(()) => {
                    let verified = neorf_verify_file(&staging.part, item).await;
                    if let Err(error) = verified {
                        counters
                            .downloaded
                            .fetch_sub(transferred, Ordering::Relaxed);
                        counters.total.fetch_sub(announced, Ordering::Relaxed);
                        neorf_discard_staging(staging).await;
                        let integrity = match error {
                            NeoRFError::Integrity { .. } => error,
                            other => NeoRFError::Integrity {
                                url: url.clone(),
                                message: other.to_string(),
                            },
                        };
                        last_error = Some(integrity);
                        let wait = neorf_backoff(attempts[current]);
                        if attempts[current] >= NEORF_CANDIDATE_ATTEMPTS {
                            match neorf_next_ready(&candidates, &attempts, current, &self.health) {
                                Some(next) => {
                                    neorf_discard_staging(staging).await;
                                    current = next;
                                    continue;
                                }
                                None => break,
                            }
                        }
                        neorf_select_sleep(&self.cancel, wait).await?;
                        continue;
                    }
                    if self.cancel.is_cancelled() {
                        counters
                            .downloaded
                            .fetch_sub(transferred, Ordering::Relaxed);
                        counters.total.fetch_sub(announced, Ordering::Relaxed);
                        neorf_discard_staging(staging).await;
                        return Err(NeoRFError::Cancelled);
                    }
                    if let Err(error) = self.publish(staging, item).await {
                        counters
                            .downloaded
                            .fetch_sub(transferred, Ordering::Relaxed);
                        counters.total.fetch_sub(announced, Ordering::Relaxed);
                        return Err(error);
                    }
                    emitter.progress(counters, &item.label, false);
                    return Ok(());
                }
                Err(failure) => {
                    counters
                        .downloaded
                        .fetch_sub(transferred, Ordering::Relaxed);
                    counters.total.fetch_sub(announced, Ordering::Relaxed);
                    if self.cancel.is_cancelled() || matches!(failure.error, NeoRFError::Cancelled)
                    {
                        neorf_discard_staging(staging).await;
                        return Err(NeoRFError::Cancelled);
                    }
                    if failure.reset {
                        neorf_discard_staging(staging).await;
                    }
                    if let Some(status) = failure.status {
                        let cooldown = failure.retry_after.unwrap_or_else(|| match status {
                            429 => NEORF_RATE_LIMIT_COOLDOWN,
                            503 => Duration::from_secs(5),
                            _ => Duration::ZERO,
                        });
                        if !cooldown.is_zero() {
                            self.health.cool(&url, cooldown.min(NEORF_MAX_RETRY_AFTER));
                        }
                    }
                    let status = failure.status;
                    let reset = failure.reset;
                    last_error = Some(failure.error);
                    if !failure.retryable {
                        if let Some(next) =
                            neorf_next_ready(&candidates, &attempts, current, &self.health)
                        {
                            neorf_discard_staging(staging).await;
                            current = next;
                            continue;
                        }
                        neorf_discard_staging(staging).await;
                        break;
                    }
                    if !reset
                        && let Some(next) =
                            neorf_next_ready(&candidates, &attempts, current, &self.health)
                        && status == Some(429)
                    {
                        neorf_discard_staging(staging).await;
                        current = next;
                        continue;
                    }
                    if attempts[current] >= NEORF_CANDIDATE_ATTEMPTS || made >= limit {
                        match neorf_next_ready(&candidates, &attempts, current, &self.health) {
                            Some(next) => {
                                neorf_discard_staging(staging).await;
                                current = next;
                                continue;
                            }
                            None => break,
                        }
                    }
                    let wait = if status == Some(416) {
                        Duration::ZERO
                    } else if let Some(after) = failure.retry_after {
                        after.min(NEORF_MAX_RETRY_AFTER)
                    } else {
                        neorf_backoff(attempts[current])
                    };
                    if self.health.cooling_for(&url).is_some()
                        && let Some(next) =
                            neorf_next_ready(&candidates, &attempts, current, &self.health)
                    {
                        neorf_discard_staging(staging).await;
                        current = next;
                        continue;
                    }
                    neorf_select_sleep(&self.cancel, wait).await?;
                }
            }
        }
        Err(NeoRFError::Download {
            url: last_url,
            attempts: made,
            source: Box::new(last_error.unwrap_or(NeoRFError::Cancelled)),
        })
    }

    async fn download_once(
        &self,
        item: &NeoRFDownloadItem,
        url: &str,
        staging: &NeoRFStaging,
        mut resume: Option<NeoRFResumeState>,
        sink: &NeoRFAttemptSink<'_>,
    ) -> Result<(), NeoRFAttemptFailure> {
        if let Some(state) = resume.as_ref()
            && state.written == state.total
        {
            return Ok(());
        }
        tokio::fs::create_dir_all(&staging.dir)
            .await
            .map_err(|source| NeoRFAttemptFailure::io(&staging.dir, source))?;
        tokio::select! {
            biased;
            _ = self.cancel.cancelled() => return Err(NeoRFAttemptFailure::cancelled()),
            _ = self.limiter.acquire() => {}
        }
        let mut request = self
            .http
            .inner()
            .get(url)
            .header(ACCEPT_ENCODING, "identity");
        if let Some(state) = &resume
            && let Some(validator) = state.validator()
        {
            request = request
                .header(RANGE, format!("bytes={}-", state.written))
                .header(IF_RANGE, validator);
        }
        let mut response = tokio::select! {
            biased;
            _ = self.cancel.cancelled() => return Err(NeoRFAttemptFailure::cancelled()),
            response = request.send() => match response {
                Ok(response) => response,
                Err(error) => return Err(NeoRFAttemptFailure::transport(error)),
            },
        };
        let status = response.status().as_u16();
        if let Some(state) = resume.take() {
            if status == 206 {
                let etag_matches = match state.etag.as_deref() {
                    Some(expected) => neorf_header_value(&response, ETAG) == Some(expected),
                    None => true,
                };
                let modified_matches = match state.last_modified.as_deref() {
                    Some(expected) => {
                        neorf_header_value(&response, LAST_MODIFIED) == Some(expected)
                    }
                    None => true,
                };
                let range = neorf_header_value(&response, CONTENT_RANGE)
                    .and_then(neorf_parse_content_range);
                let length = neorf_header_value(&response, CONTENT_LENGTH)
                    .and_then(|value| value.parse::<u64>().ok());
                let valid = neorf_identity_encoding(&response)
                    && etag_matches
                    && modified_matches
                    && length == Some(state.total.saturating_sub(state.written))
                    && range == Some((state.written, state.total.saturating_sub(1), state.total));
                if !valid {
                    return Err(NeoRFAttemptFailure::integrity(
                        url,
                        "server returned an invalid partial response for the saved download",
                        true,
                        true,
                    ));
                }
                resume = Some(state);
            } else if status == 200 {
                sink.drop_prefix(state.written, Some(state.total));
                resume = None;
                let _ = tokio::fs::remove_file(&staging.state).await;
            } else if status == 416 {
                return Err(NeoRFAttemptFailure {
                    error: NeoRFError::Status {
                        status,
                        url: url.to_owned(),
                    },
                    retryable: true,
                    reset: true,
                    status: Some(status),
                    retry_after: None,
                });
            } else {
                return Err(neorf_status_failure(response, url, status));
            }
        } else if status != 200 {
            return Err(neorf_status_failure(response, url, status));
        }

        if !neorf_identity_encoding(&response) {
            return Err(NeoRFAttemptFailure::integrity(
                url,
                "content encoding changed during download",
                true,
                false,
            ));
        }
        let content_length = neorf_header_value(&response, CONTENT_LENGTH)
            .and_then(|value| value.parse::<u64>().ok());
        let resumed = resume.is_some();
        let mut state = if let Some(state) = resume {
            Some(state)
        } else {
            let total = match (item.size, content_length) {
                (Some(expected), Some(actual)) if expected != actual => {
                    return Err(NeoRFAttemptFailure::integrity(
                        url,
                        format!(
                            "downloaded size differs from manifest: expected {expected}, got {actual}"
                        ),
                        true,
                        true,
                    ));
                }
                (Some(expected), _) => Some(expected),
                (None, Some(actual)) => Some(actual),
                (None, None) => None,
            };
            let etag = neorf_strong_etag(neorf_header_value(&response, ETAG));
            let modified = neorf_header_value(&response, LAST_MODIFIED).map(str::to_owned);
            total.filter(|total| *total > 0).and_then(|total| {
                if etag.is_none() && modified.is_none() {
                    return None;
                }
                Some(NeoRFResumeState {
                    version: NEORF_STATE_VERSION,
                    url: url.to_owned(),
                    sha1: neorf_normalized_sha1(item.sha1.as_deref()),
                    size: item.size,
                    etag,
                    last_modified: modified,
                    total,
                    written: 0,
                })
            })
        };
        let mut file = if resumed {
            OpenOptions::new()
                .append(true)
                .open(&staging.part)
                .await
                .map_err(|source| NeoRFAttemptFailure::io(&staging.part, source))?
        } else {
            let file = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(&staging.part)
                .await
                .map_err(|source| NeoRFAttemptFailure::io(&staging.part, source))?;
            if let Some(state) = &state {
                neorf_save_resume(staging, state);
            }
            file
        };
        let mut written = state.as_ref().map(|state| state.written).unwrap_or(0);
        if !resumed && item.size.is_none() {
            let total = state.as_ref().map(|state| state.total).or(content_length);
            if let Some(total) = total {
                sink.size(total);
            }
        }
        let mut next_checkpoint = written.saturating_add(NEORF_CHECKPOINT_BYTES);
        let mut last_checkpoint = Instant::now();
        let result: Result<(), NeoRFAttemptFailure> = async {
            loop {
                let next = tokio::select! {
                    biased;
                    _ = self.cancel.cancelled() => return Err(NeoRFAttemptFailure::cancelled()),
                    chunk = response.chunk() => chunk,
                };
                let chunk = match next {
                    Ok(chunk) => chunk,
                    Err(error) => {
                        if let Some(state) = &mut state {
                            state.written = written;
                            neorf_save_resume(staging, state);
                        }
                        return Err(NeoRFAttemptFailure::transport(error));
                    }
                };
                let Some(chunk) = chunk else {
                    break;
                };
                if let Some(state) = &state
                    && written.saturating_add(chunk.len() as u64) > state.total
                {
                    return Err(NeoRFAttemptFailure::integrity(
                        url,
                        "response body is larger than the expected size",
                        true,
                        true,
                    ));
                }
                file.write_all(&chunk)
                    .await
                    .map_err(|source| NeoRFAttemptFailure::io(&staging.part, source))?;
                written += chunk.len() as u64;
                sink.bytes(chunk.len() as u64);
                if let Some(state) = &mut state
                    && (written >= next_checkpoint
                        || last_checkpoint.elapsed() >= NEORF_CHECKPOINT_INTERVAL)
                {
                    state.written = written;
                    neorf_save_resume(staging, state);
                    next_checkpoint = written.saturating_add(NEORF_CHECKPOINT_BYTES);
                    last_checkpoint = Instant::now();
                }
            }
            file.flush()
                .await
                .map_err(|source| NeoRFAttemptFailure::io(&staging.part, source))?;
            file.sync_all()
                .await
                .map_err(|source| NeoRFAttemptFailure::io(&staging.part, source))?;
            if let Some(expected) = item.size
                && written != expected
            {
                if let Some(state) = &mut state {
                    state.written = written;
                    neorf_save_resume(staging, state);
                }
                return Err(NeoRFAttemptFailure::integrity(
                    url,
                    format!(
                        "downloaded size differs from manifest: expected {expected}, got {written}"
                    ),
                    false,
                    true,
                ));
            }
            if let Some(state) = &mut state {
                state.written = written;
                neorf_save_resume(staging, state);
            }
            Ok(())
        }
        .await;
        drop(file);
        match result {
            Ok(()) => Ok(()),
            Err(mut failure) => {
                if state.is_none() {
                    failure.reset = true;
                }
                if let Some(state) = &state {
                    let keep = written == state.total
                        || (failure.retryable && written > 0 && !failure.reset);
                    if keep {
                        failure.reset = false;
                    } else if failure.reset {
                        let _ = tokio::fs::remove_file(&staging.state).await;
                    }
                }
                if !failure.retryable && !failure.reset {
                    failure.reset = true;
                }
                Err(failure)
            }
        }
    }

    async fn publish(
        &self,
        staging: &NeoRFStaging,
        item: &NeoRFDownloadItem,
    ) -> Result<(), NeoRFError> {
        if item.executable {
            neorf_set_executable(&staging.part).await?;
        }
        if let Some(parent) = item.path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|source| NeoRFError::Io {
                    path: parent.display().to_string(),
                    source,
                })?;
        }
        tokio::fs::rename(&staging.part, &item.path)
            .await
            .map_err(|source| NeoRFError::Io {
                path: item.path.display().to_string(),
                source,
            })?;
        if let Some(parent) = item.path.parent() {
            neorf_sync_directory(parent).await;
        }
        let _ = tokio::fs::remove_file(&staging.state).await;
        let _ = tokio::fs::remove_file(&staging.state_tmp).await;
        let _ = tokio::fs::remove_dir(&staging.dir).await;
        Ok(())
    }
}

fn neorf_next_ready(
    candidates: &[String],
    attempts: &[u32],
    current: usize,
    health: &NeoRFHostHealth,
) -> Option<usize> {
    if candidates.len() <= 1 {
        return None;
    }
    (1..candidates.len())
        .map(|offset| (current + offset) % candidates.len())
        .find(|index| {
            attempts[*index] < NEORF_CANDIDATE_ATTEMPTS
                && health.cooling_for(&candidates[*index]).is_none()
        })
        .or_else(|| {
            candidates
                .iter()
                .enumerate()
                .filter(|(index, _)| {
                    *index != current && attempts[*index] < NEORF_CANDIDATE_ATTEMPTS
                })
                .min_by_key(|(_, url)| health.cooling_for(url).unwrap_or(Duration::ZERO))
                .map(|(index, _)| index)
        })
}

fn neorf_status_failure(
    response: reqwest::Response,
    url: &str,
    status: u16,
) -> NeoRFAttemptFailure {
    let after = neorf_retry_after(&response);
    NeoRFAttemptFailure {
        error: NeoRFError::Status {
            status,
            url: url.to_owned(),
        },
        retryable: matches!(status, 408 | 425 | 429 | 500..=599),
        reset: false,
        status: Some(status),
        retry_after: after,
    }
}

async fn neorf_select_sleep(
    cancel: &NeoRFCancelToken,
    duration: Duration,
) -> Result<(), NeoRFError> {
    if duration.is_zero() {
        return Ok(());
    }
    tokio::select! {
        biased;
        _ = cancel.cancelled() => Err(NeoRFError::Cancelled),
        _ = tokio::time::sleep(duration) => Ok(()),
    }
}

async fn neorf_verify_file(path: &Path, item: &NeoRFDownloadItem) -> Result<(), NeoRFError> {
    let metadata = tokio::fs::metadata(path)
        .await
        .map_err(|_| NeoRFError::Integrity {
            url: item.url.clone(),
            message: "downloaded file is missing".to_owned(),
        })?;
    if let Some(expected) = item.size
        && metadata.len() != expected
    {
        return Err(NeoRFError::Integrity {
            url: item.url.clone(),
            message: format!(
                "downloaded size differs from manifest: expected {expected}, got {}",
                metadata.len()
            ),
        });
    }
    if let Some(expected) = neorf_normalized_sha1(item.sha1.as_deref()) {
        let path = path.to_path_buf();
        let actual =
            tokio::task::spawn_blocking(move || crate::foundation::hash::neorf_sha1_file(&path))
                .await
                .map_err(NeoRFError::Join)?
                .map_err(|source| NeoRFError::Io {
                    path: item.path.display().to_string(),
                    source,
                })?;
        if !actual.eq_ignore_ascii_case(&expected) {
            return Err(NeoRFError::Integrity {
                url: item.url.clone(),
                message: format!("SHA-1 mismatch: expected {expected}, got {actual}"),
            });
        }
    }
    Ok(())
}

#[cfg(unix)]
async fn neorf_sync_directory(path: &Path) {
    let path = path.to_path_buf();
    let _ = tokio::task::spawn_blocking(move || {
        if let Ok(directory) = std::fs::File::open(path) {
            let _ = directory.sync_all();
        }
    })
    .await;
}

#[cfg(not(unix))]
async fn neorf_sync_directory(_path: &Path) {}

#[cfg(unix)]
async fn neorf_set_executable(path: &Path) -> Result<(), NeoRFError> {
    use std::os::unix::fs::PermissionsExt;
    let metadata = tokio::fs::metadata(path)
        .await
        .map_err(|source| NeoRFError::Io {
            path: path.display().to_string(),
            source,
        })?;
    let mut permissions = metadata.permissions();
    permissions.set_mode(permissions.mode() | 0o755);
    tokio::fs::set_permissions(path, permissions)
        .await
        .map_err(|source| NeoRFError::Io {
            path: path.display().to_string(),
            source,
        })
}

#[cfg(not(unix))]
async fn neorf_set_executable(_path: &Path) -> Result<(), NeoRFError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrency_clamps_to_supported_range() {
        use crate::foundation::options::{NEORF_MAX_CONCURRENCY, NEORF_MIN_CONCURRENCY};
        assert_eq!(NEORF_MIN_CONCURRENCY, 1);
        assert_eq!(NEORF_MAX_CONCURRENCY, 64);

        let mut options = crate::foundation::options::NeoRFLaunchOptions::new("/root", "1.20.1");
        options.download_concurrency = 0;
        assert_eq!(options.concurrency(), 1);
        options.download_concurrency = 1;
        assert_eq!(options.concurrency(), 1);
        options.download_concurrency = 32;
        assert_eq!(options.concurrency(), 32);
        options.download_concurrency = 64;
        assert_eq!(options.concurrency(), 64);
        options.download_concurrency = 999;
        assert_eq!(options.concurrency(), 64);
    }

    #[test]
    fn unlimited_limiter_never_blocks() {
        let limiter = NeoRFRateLimiter::unlimited();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let started = Instant::now();
        rt.block_on(async {
            for _ in 0..100 {
                limiter.acquire().await;
            }
        });
        assert!(started.elapsed() < Duration::from_millis(200));
    }

    #[test]
    fn rate_limiter_actually_throttles() {
        let limiter = NeoRFRateLimiter::new(20);
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let started = Instant::now();
        rt.block_on(async {
            for _ in 0..40 {
                limiter.acquire().await;
            }
        });
        assert!(started.elapsed() >= Duration::from_millis(700));
    }

    #[test]
    fn downloader_clamps_concurrency() {
        let http = NeoRFHttpClient::new().unwrap();
        assert_eq!(NeoRFDownloader::new(http.clone(), 0).concurrency, 1);
        assert_eq!(NeoRFDownloader::new(http.clone(), 128).concurrency, 64);
        assert_eq!(NeoRFDownloader::new(http, 16).concurrency, 16);
    }

    #[test]
    fn progress_emitter_coalesces_across_workers_and_always_reports_final_values() {
        let counters = NeoRFCounters {
            downloaded: AtomicU64::new(100),
            total: AtomicU64::new(200),
            files_done: AtomicUsize::new(0),
            files_total: 2,
        };
        let seen = Arc::new(Mutex::new(Vec::new()));
        let captured = seen.clone();
        let emitter = NeoRFProgressEmitter::new(Arc::new(move |progress| {
            captured.lock().unwrap().push(progress.clone());
        }));

        for _ in 0..10_000 {
            counters.downloaded.fetch_add(2048, Ordering::Relaxed);
            emitter.progress(&counters, "worker", false);
        }
        assert_eq!(seen.lock().unwrap().len(), 1);
        counters.files_done.store(2, Ordering::Relaxed);
        counters.downloaded.store(200, Ordering::Relaxed);
        emitter.progress(&counters, "完成", true);
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[1].downloaded, 200);
        assert_eq!(seen[1].total, 200);
        assert_eq!(seen[1].files_done, 2);
        assert_eq!(seen[1].files_total, 2);
        assert_eq!(seen[1].label, "完成");
    }

    #[test]
    fn content_range_is_strict() {
        assert_eq!(neorf_parse_content_range("bytes 0-9/10"), Some((0, 9, 10)));
        assert_eq!(neorf_parse_content_range("bytes 10-8/20"), None);
        assert_eq!(neorf_parse_content_range("bytes 0-19/10"), None);
        assert_eq!(neorf_parse_content_range("bytes */10"), None);
    }
}
