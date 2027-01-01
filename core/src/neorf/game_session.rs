use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::sync::Notify;

use crate::api::types::{NeoRFGameLogPage, NeoRFProcessStatusView};
use crate::foundation::cancel::NeoRFCancelToken;

pub const NEORF_NORMAL_CLOSE_GRACE: Duration = Duration::from_secs(8);
const NEORF_LOG_RING_LIMIT: usize = 3000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeoRFGameState {
    Idle,
    Preparing,
    Starting,
    Running,
    Stopping,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeoRFExitReason {
    Normal,
    Stopped,
    ForceStopped,
    Crashed,
    LaunchFailed,
    Cancelled,
}

impl NeoRFExitReason {
    pub fn code(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Stopped => "stopped",
            Self::ForceStopped => "force_stopped",
            Self::Crashed => "crashed",
            Self::LaunchFailed => "launch_failed",
            Self::Cancelled => "cancelled",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct NeoRFExitRecord {
    pub exit_code: Option<i32>,
    pub reason: NeoRFExitReason,
    pub message: Option<String>,
    pub instance_id: Option<String>,
    pub pid: Option<u32>,
    pub log_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NeoRFGameSnapshot {
    pub state: NeoRFGameState,
    pub exit_code: Option<i32>,
    pub exit_reason: Option<String>,
    pub message: Option<String>,
    pub pid: Option<u32>,
    pub instance_id: Option<String>,
    pub stage: Option<String>,
    pub log_path: Option<String>,
}

impl NeoRFGameSnapshot {
    pub fn view(&self) -> NeoRFProcessStatusView {
        NeoRFProcessStatusView {
            running: self.state == NeoRFGameState::Running,
            stopping: self.state == NeoRFGameState::Stopping,
            starting: matches!(
                self.state,
                NeoRFGameState::Preparing | NeoRFGameState::Starting
            ),
            exit_code: self.exit_code,
            exit_reason: self.exit_reason.clone(),
            message: self.message.clone(),
            pid: self.pid,
            instance_id: self.instance_id.clone(),
            stage: self.stage.clone(),
            log_path: self.log_path.clone(),
        }
    }
}

struct NeoRFGameEntry {
    state: NeoRFGameState,
    pid: u32,
    exit_code: Option<i32>,
    stop: Arc<Notify>,
    cancel: NeoRFCancelToken,
    instance_id: String,
    log_path: Option<String>,
    stage: String,
    stop_requested: bool,
    forced: bool,
    crash_signal: bool,
}

struct NeoRFManagerState {
    entry: Option<NeoRFGameEntry>,
    exited: Option<NeoRFExitRecord>,
    next_id: u64,
    instance_lock: Option<NeoRFInstanceLock>,
}

struct NeoRFLogLine {
    seq: u64,
    text: String,
}

struct NeoRFLogStore {
    session_id: u64,
    first_seq: u64,
    next_seq: u64,
    lines: VecDeque<NeoRFLogLine>,
    file: Option<File>,
}

impl NeoRFLogStore {
    fn new(session_id: u64) -> Self {
        Self {
            session_id,
            first_seq: 1,
            next_seq: 1,
            lines: VecDeque::new(),
            file: None,
        }
    }

    fn append(&mut self, text: String) {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        if let Some(file) = &mut self.file {
            let _ = file.write_all(text.as_bytes());
            let _ = file.write_all(b"\n");
            let _ = file.flush();
        }
        self.lines.push_back(NeoRFLogLine { seq, text });
        while self.lines.len() > NEORF_LOG_RING_LIMIT {
            self.lines.pop_front();
        }
        if let Some(first) = self.lines.front() {
            self.first_seq = first.seq;
        } else {
            self.first_seq = self.next_seq;
        }
    }
}

pub struct NeoRFGameManager {
    state: Mutex<NeoRFManagerState>,
    changed: Mutex<Option<Arc<Notify>>>,
    logs: Mutex<NeoRFLogStore>,
    secrets: Mutex<Vec<String>>,
}

pub(crate) struct NeoRFStartRegistration {
    pub stop: Arc<Notify>,
}

impl NeoRFGameManager {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(NeoRFManagerState {
                entry: None,
                exited: None,
                next_id: 0,
                instance_lock: None,
            }),
            changed: Mutex::new(None),
            logs: Mutex::new(NeoRFLogStore::new(0)),
            secrets: Mutex::new(Vec::new()),
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, NeoRFManagerState> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn change_signal(&self) -> Arc<Notify> {
        let mut changed = self
            .changed
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        changed
            .get_or_insert_with(|| Arc::new(Notify::new()))
            .clone()
    }

    fn notify_changed(&self) {
        let signal = self
            .changed
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone();
        if let Some(signal) = signal {
            signal.notify_waiters();
        }
    }

    pub(crate) fn snapshot(&self) -> NeoRFGameSnapshot {
        let state = self.lock();
        if let Some(entry) = &state.entry {
            return NeoRFGameSnapshot {
                state: entry.state,
                exit_code: entry.exit_code,
                exit_reason: None,
                message: None,
                pid: (entry.pid != 0).then_some(entry.pid),
                instance_id: Some(entry.instance_id.clone()),
                stage: Some(entry.stage.clone()),
                log_path: entry.log_path.clone(),
            };
        }
        if let Some(exited) = &state.exited {
            return NeoRFGameSnapshot {
                state: NeoRFGameState::Idle,
                exit_code: exited.exit_code,
                exit_reason: Some(exited.reason.code().to_owned()),
                message: exited.message.clone(),
                pid: exited.pid,
                instance_id: exited.instance_id.clone(),
                stage: Some("exited".to_owned()),
                log_path: exited.log_path.clone(),
            };
        }
        NeoRFGameSnapshot {
            state: NeoRFGameState::Idle,
            exit_code: None,
            exit_reason: None,
            message: None,
            pid: None,
            instance_id: None,
            stage: None,
            log_path: None,
        }
    }

    pub fn begin_start(&self, instance_id: &str, lock_key: &str) -> Result<u64, String> {
        let mut state = self.lock();
        if state
            .entry
            .as_ref()
            .is_some_and(|entry| entry.state != NeoRFGameState::Idle)
        {
            return Err(match state.entry.as_ref().map(|entry| entry.state) {
                Some(NeoRFGameState::Stopping) => "游戏正在结束，请稍候".to_owned(),
                Some(NeoRFGameState::Running) => "游戏正在运行".to_owned(),
                _ => "游戏正在启动".to_owned(),
            });
        }
        let instance_lock = NeoRFInstanceLock::acquire(lock_key)?;
        state.exited = None;
        state.next_id = state.next_id.wrapping_add(1);
        let id = state.next_id;
        state.instance_lock = Some(instance_lock);
        state.entry = Some(NeoRFGameEntry {
            state: NeoRFGameState::Preparing,
            pid: 0,
            exit_code: None,
            stop: Arc::new(Notify::new()),
            cancel: NeoRFCancelToken::new(),
            instance_id: instance_id.to_owned(),
            log_path: None,
            stage: "准备启动".to_owned(),
            stop_requested: false,
            forced: false,
            crash_signal: false,
        });
        *self.logs.lock().unwrap_or_else(|error| error.into_inner()) = NeoRFLogStore::new(id);
        self.secrets
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clear();
        drop(state);
        self.notify_changed();
        Ok(id)
    }

    pub(crate) fn cancel_token(&self, id: u64) -> Option<NeoRFCancelToken> {
        let state = self.lock();
        let entry = state.entry.as_ref()?;
        (state.next_id == id && entry.state != NeoRFGameState::Idle).then(|| entry.cancel.clone())
    }

    pub(crate) fn set_secrets(&self, secrets: Vec<String>) {
        let mut slot = self
            .secrets
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        *slot = secrets
            .into_iter()
            .filter(|value| !value.is_empty())
            .collect();
    }

    pub(crate) fn set_stage(&self, id: u64, stage: impl Into<String>) {
        let mut state = self.lock();
        if state.next_id == id
            && let Some(entry) = state.entry.as_mut()
        {
            entry.stage = stage.into();
            drop(state);
            self.notify_changed();
        }
    }

    pub(crate) fn attach_log(&self, id: u64, path: PathBuf) {
        let path_text = path.display().to_string();
        {
            let mut state = self.lock();
            if state.next_id != id {
                return;
            }
            if let Some(entry) = state.entry.as_mut() {
                entry.log_path = Some(path_text);
            }
        }
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .ok();
        let mut logs = self.logs.lock().unwrap_or_else(|error| error.into_inner());
        if logs.session_id == id {
            logs.file = file;
        }
        drop(logs);
        self.notify_changed();
    }

    fn close_log_file(&self, id: u64) {
        let mut logs = self.logs.lock().unwrap_or_else(|error| error.into_inner());
        if logs.session_id == id {
            logs.file = None;
        }
    }

    pub(crate) fn append_log(&self, id: u64, line: &str) {
        let secrets = self
            .secrets
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone();
        let mut text = line.replace('\0', "");
        for secret in &secrets {
            if !secret.is_empty() {
                text = text.replace(secret, "***");
            }
        }
        let mut logs = self.logs.lock().unwrap_or_else(|error| error.into_inner());
        if logs.session_id == id {
            logs.append(text);
        }
    }

    pub(crate) fn log_page(&self, since: u64, limit: u32) -> NeoRFGameLogPage {
        let logs = self.logs.lock().unwrap_or_else(|error| error.into_inner());
        let limit = limit.clamp(1, NEORF_LOG_RING_LIMIT as u32) as usize;
        let stale_offset = since >= logs.next_seq && since != 0;
        let missed_lines = since != 0 && since.saturating_add(1) < logs.first_seq;
        let reset = stale_offset || missed_lines;
        let mut lines = Vec::new();
        let mut next_offset = since;
        for line in logs.lines.iter() {
            if !reset && line.seq <= since {
                continue;
            }
            if lines.len() >= limit {
                break;
            }
            next_offset = line.seq;
            lines.push(line.text.clone());
        }
        if reset && lines.is_empty() {
            next_offset = logs.next_seq.saturating_sub(1);
        }
        NeoRFGameLogPage {
            session_id: logs.session_id,
            lines,
            next_offset,
            reset,
        }
    }

    pub(crate) fn mark_running(&self, id: u64, pid: u32) -> Option<NeoRFStartRegistration> {
        let mut state = self.lock();
        if state.next_id != id {
            return None;
        }
        let entry = state.entry.as_mut()?;
        if !matches!(
            entry.state,
            NeoRFGameState::Preparing | NeoRFGameState::Starting | NeoRFGameState::Stopping
        ) || entry.pid != 0
        {
            return None;
        }
        entry.pid = pid;
        if entry.state == NeoRFGameState::Preparing {
            entry.state = NeoRFGameState::Starting;
        }
        entry.stage = "等待游戏窗口".to_owned();
        let registration = NeoRFStartRegistration {
            stop: entry.stop.clone(),
        };
        drop(state);
        self.notify_changed();
        Some(registration)
    }

    pub(crate) fn mark_ready(&self, id: u64) {
        let mut state = self.lock();
        if state.next_id != id {
            return;
        }
        if let Some(entry) = state.entry.as_mut()
            && entry.state == NeoRFGameState::Starting
        {
            entry.state = NeoRFGameState::Running;
            entry.stage = "游戏运行中".to_owned();
            drop(state);
            self.notify_changed();
        }
    }

    pub fn begin_stop(&self, id: u64) -> Result<Option<u32>, String> {
        let mut state = self.lock();
        if state.next_id != id {
            return Err("游戏尚未运行或已经结束".to_owned());
        }
        let entry = state
            .entry
            .as_mut()
            .ok_or_else(|| "游戏未在运行".to_owned())?;
        if entry.state == NeoRFGameState::Stopping {
            return Err("游戏已经在结束".to_owned());
        }
        if !matches!(
            entry.state,
            NeoRFGameState::Preparing | NeoRFGameState::Starting | NeoRFGameState::Running
        ) {
            return Err("游戏尚未运行或已经结束".to_owned());
        }
        entry.state = NeoRFGameState::Stopping;
        entry.stop_requested = true;
        entry.stage = "正在关闭游戏".to_owned();
        let pid = (entry.pid != 0).then_some(entry.pid);
        let stop = entry.stop.clone();
        let cancel = entry.cancel.clone();
        drop(state);
        cancel.cancel();
        stop.notify_one();
        self.notify_changed();
        Ok(pid)
    }

    pub fn begin_stop_current(&self) -> Result<(u64, Option<u32>), String> {
        let id = { self.lock().next_id };
        let pid = self.begin_stop(id)?;
        Ok((id, pid))
    }

    pub(crate) fn mark_forced(&self, id: u64) {
        let mut state = self.lock();
        if state.next_id == id
            && let Some(entry) = state.entry.as_mut()
        {
            entry.forced = true;
            entry.stage = "正在强制结束".to_owned();
            drop(state);
            self.notify_changed();
        }
    }

    pub(crate) fn note_crash_signal(&self, id: u64, line: &str) {
        let lower = line.to_ascii_lowercase();
        if lower.contains("[chat]") {
            return;
        }
        let marked = lower.contains("crash report saved to")
            || lower.contains("this crash report has been saved to")
            || lower.contains("could not save crash report to")
            || lower.contains("/error]: unable to launch")
            || lower.contains(
                "an exception was thrown, the game will display an error screen and halt.",
            )
            || lower.contains("could not create the java virtual machine")
            || lower.contains("error occurred during initialization of vm")
            || lower.contains("a fatal exception has occurred. program will exit.");
        if !marked {
            return;
        }
        let mut state = self.lock();
        if state.next_id == id
            && let Some(entry) = state.entry.as_mut()
            && entry.state != NeoRFGameState::Idle
        {
            entry.crash_signal = true;
        }
    }

    pub fn mark_exited(&self, id: u64, code: Option<i32>) {
        let mut state = self.lock();
        if state.next_id != id {
            return;
        }
        let Some(entry) = state.entry.take() else {
            return;
        };
        if entry.pid == 0 {
            state.entry = Some(entry);
            return;
        }
        let ready = entry.state == NeoRFGameState::Running;
        let reason = if entry.forced {
            NeoRFExitReason::ForceStopped
        } else if entry.stop_requested {
            NeoRFExitReason::Stopped
        } else if !ready {
            NeoRFExitReason::Crashed
        } else if !entry.crash_signal && code == Some(0) {
            NeoRFExitReason::Normal
        } else {
            NeoRFExitReason::Crashed
        };
        let message = match reason {
            NeoRFExitReason::Normal => None,
            NeoRFExitReason::Stopped => None,
            NeoRFExitReason::ForceStopped => Some("游戏未在等待时间内退出，已强制结束".to_owned()),
            NeoRFExitReason::Crashed if !ready => Some("游戏在完成启动前退出".to_owned()),
            NeoRFExitReason::Crashed if entry.crash_signal => Some("游戏报告了崩溃".to_owned()),
            NeoRFExitReason::Crashed => Some("游戏异常退出".to_owned()),
            _ => None,
        };
        state.exited = Some(NeoRFExitRecord {
            exit_code: code,
            reason,
            message,
            instance_id: Some(entry.instance_id),
            pid: Some(entry.pid),
            log_path: entry.log_path,
        });
        state.instance_lock = None;
        drop(state);
        self.close_log_file(id);
        self.notify_changed();
    }

    pub fn fail_start(&self, id: u64, message: String) {
        let mut state = self.lock();
        if state.next_id != id {
            return;
        }
        let Some(entry) = state.entry.take() else {
            return;
        };
        if entry.pid != 0 {
            state.entry = Some(entry);
            return;
        }
        let reason = if entry.stop_requested {
            NeoRFExitReason::Cancelled
        } else {
            NeoRFExitReason::LaunchFailed
        };
        state.exited = Some(NeoRFExitRecord {
            exit_code: None,
            reason,
            message: Some(if reason == NeoRFExitReason::Cancelled {
                "已取消启动".to_owned()
            } else {
                message
            }),
            instance_id: Some(entry.instance_id),
            pid: None,
            log_path: entry.log_path,
        });
        state.instance_lock = None;
        drop(state);
        self.close_log_file(id);
        self.notify_changed();
    }

    pub(crate) async fn wait_until_exited(&self, id: u64, timeout: Duration) -> NeoRFGameSnapshot {
        let changed = self.change_signal();
        let deadline = Instant::now() + timeout;
        loop {
            let notified = changed.notified();
            let still_alive = {
                let state = self.lock();
                state.next_id == id && state.entry.is_some()
            };
            if !still_alive {
                return self.snapshot();
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return self.snapshot();
            }
            let slice = remaining.min(Duration::from_millis(100));
            if tokio::time::timeout(slice, notified).await.is_err() {
                if Instant::now() >= deadline {
                    return self.snapshot();
                }
                continue;
            }
            if Instant::now() >= deadline {
                return self.snapshot();
            }
        }
    }
}

#[cfg(windows)]
pub(crate) struct NeoRFInstanceLock {
    handle: usize,
}

#[cfg(windows)]
unsafe impl Send for NeoRFInstanceLock {}

#[cfg(windows)]
impl NeoRFInstanceLock {
    pub(crate) fn acquire(key: &str) -> Result<Self, String> {
        use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
        use windows_sys::Win32::System::Threading::CreateMutexW;

        let digest = crate::foundation::hash::neorf_sha1_bytes(key.to_ascii_lowercase().as_bytes());
        let name = format!("Local\\NeoRF-Game-{}", &digest[..32]);
        let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let handle = unsafe { CreateMutexW(std::ptr::null(), 1, wide.as_ptr()) };
        if handle.is_null() {
            return Err("无法取得实例启动锁".to_owned());
        }
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe { CloseHandle(handle) };
            return Err("该实例已在运行，或正在由另一个启动器启动".to_owned());
        }
        Ok(Self {
            handle: handle as usize,
        })
    }
}

#[cfg(windows)]
impl Drop for NeoRFInstanceLock {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::ReleaseMutex;
        unsafe {
            ReleaseMutex(self.handle as windows_sys::Win32::Foundation::HANDLE);
            CloseHandle(self.handle as windows_sys::Win32::Foundation::HANDLE);
        }
    }
}

#[cfg(not(windows))]
pub(crate) struct NeoRFInstanceLock {
    path: PathBuf,
}

#[cfg(not(windows))]
impl NeoRFInstanceLock {
    pub(crate) fn acquire(key: &str) -> Result<Self, String> {
        let digest = crate::foundation::hash::neorf_sha1_bytes(key.as_bytes());
        let path = std::env::temp_dir().join(format!("neorf-game-{}.lock", &digest[..32]));
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|_| "该实例已在运行，或正在由另一个启动器启动".to_owned())?;
        Ok(Self { path })
    }
}

#[cfg(not(windows))]
impl Drop for NeoRFInstanceLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_lifecycle_is_atomic_and_single_session() {
        let manager = NeoRFGameManager::new();
        let id = manager
            .begin_start("1.21.1", "test-single-session")
            .unwrap();
        assert_eq!(manager.snapshot().state, NeoRFGameState::Preparing);
        assert!(
            manager
                .begin_start("1.21.1", "test-single-session")
                .is_err()
        );
        manager.mark_running(id, 42).unwrap();
        assert_eq!(manager.snapshot().state, NeoRFGameState::Starting);
        assert!(!manager.snapshot().view().running);
        assert!(
            manager
                .begin_start("1.21.1", "test-single-session")
                .is_err()
        );
        manager.mark_ready(id);
        assert_eq!(manager.snapshot().state, NeoRFGameState::Running);
        assert_eq!(manager.begin_stop(id).unwrap(), Some(42));
        assert!(manager.snapshot().view().stopping);
        assert!(manager.begin_stop(id).is_err());
        assert!(manager.mark_running(id, 42).is_none());
        assert!(manager.cancel_token(id).is_some());
        manager.mark_exited(id, Some(0));
        assert_eq!(manager.snapshot().state, NeoRFGameState::Idle);
        let exited = manager.snapshot();
        assert_eq!(exited.exit_reason.as_deref(), Some("stopped"));
        let next = manager
            .begin_start("1.21.1", "test-single-session")
            .unwrap();
        assert_ne!(next, id);
    }

    #[test]
    fn failed_and_cancelled_starts_keep_a_reason_and_release_lock() {
        let manager = NeoRFGameManager::new();
        let id = manager.begin_start("a", "test-failure-reason").unwrap();
        manager.fail_start(id, "找不到 Java".to_owned());
        let snapshot = manager.snapshot();
        assert_eq!(snapshot.state, NeoRFGameState::Idle);
        assert_eq!(snapshot.exit_reason.as_deref(), Some("launch_failed"));
        assert_eq!(snapshot.message.as_deref(), Some("找不到 Java"));
        let next = manager.begin_start("a", "test-failure-reason").unwrap();
        let _ = manager.begin_stop(next).unwrap();
        manager.fail_start(next, "ignored".to_owned());
        let snapshot = manager.snapshot();
        assert_eq!(snapshot.exit_reason.as_deref(), Some("cancelled"));
    }

    #[test]
    fn natural_exit_is_normal_only_after_ready() {
        let manager = NeoRFGameManager::new();
        let id = manager.begin_start("a", "test-natural").unwrap();
        let _ = manager.mark_running(id, 7).unwrap();
        manager.mark_exited(id, Some(0));
        assert_eq!(manager.snapshot().exit_reason.as_deref(), Some("crashed"));
        let id = manager.begin_start("a", "test-natural").unwrap();
        let _ = manager.mark_running(id, 8).unwrap();
        manager.mark_ready(id);
        manager.mark_exited(id, Some(0));
        assert_eq!(manager.snapshot().exit_reason.as_deref(), Some("normal"));
        assert_eq!(manager.snapshot().exit_code, Some(0));
    }

    #[test]
    fn nonzero_exit_and_forced_exit_are_distinct() {
        let manager = NeoRFGameManager::new();
        let id = manager.begin_start("a", "test-crash").unwrap();
        let _ = manager.mark_running(id, 9).unwrap();
        manager.mark_ready(id);
        manager.mark_exited(id, Some(3));
        assert_eq!(manager.snapshot().exit_reason.as_deref(), Some("crashed"));
        let id = manager.begin_start("a", "test-crash").unwrap();
        let _ = manager.mark_running(id, 10).unwrap();
        manager.mark_ready(id);
        let _ = manager.begin_stop(id).unwrap();
        manager.mark_forced(id);
        manager.mark_exited(id, Some(1));
        assert_eq!(
            manager.snapshot().exit_reason.as_deref(),
            Some("force_stopped")
        );
    }

    #[test]
    fn crash_marker_marks_exit_zero_as_crashed_after_ready() {
        let manager = NeoRFGameManager::new();
        let id = manager.begin_start("a", "test-crash-marker").unwrap();
        let _ = manager.mark_running(id, 11).unwrap();
        manager.mark_ready(id);
        manager.note_crash_signal(id, "[12:00:00] [main/ERROR]: This crash report has been saved to: C:\\game\\crash-reports\\crash-1.txt");
        manager.mark_exited(id, Some(0));
        let snapshot = manager.snapshot();
        assert_eq!(snapshot.exit_reason.as_deref(), Some("crashed"));
        assert_eq!(snapshot.message.as_deref(), Some("游戏报告了崩溃"));
    }

    #[test]
    fn chat_marker_and_normal_exit_stay_normal() {
        let manager = NeoRFGameManager::new();
        let id = manager.begin_start("a", "test-chat-marker").unwrap();
        let _ = manager.mark_running(id, 12).unwrap();
        manager.mark_ready(id);
        manager.note_crash_signal(
            id,
            "[12:00:00] [Render thread/INFO]: [CHAT] Crash report saved to: joke",
        );
        manager.mark_exited(id, Some(0));
        assert_eq!(manager.snapshot().exit_reason.as_deref(), Some("normal"));
    }

    #[test]
    fn stopped_game_ignores_crash_marker() {
        let manager = NeoRFGameManager::new();
        let id = manager.begin_start("a", "test-stop-marker").unwrap();
        let _ = manager.mark_running(id, 13).unwrap();
        manager.mark_ready(id);
        let _ = manager.begin_stop(id).unwrap();
        manager.note_crash_signal(
            id,
            "Crash report saved to: C:\\game\\crash-reports\\crash-1.txt",
        );
        manager.mark_exited(id, Some(0));
        assert_eq!(manager.snapshot().exit_reason.as_deref(), Some("stopped"));
    }

    #[test]
    fn stale_monitor_cannot_clear_a_new_game() {
        let manager = NeoRFGameManager::new();
        let old = manager.begin_start("a", "test-stale").unwrap();
        let _ = manager.mark_running(old, 1).unwrap();
        manager.mark_ready(old);
        manager.mark_exited(old, Some(1));
        let new = manager.begin_start("a", "test-stale").unwrap();
        let _ = manager.mark_running(new, 2).unwrap();
        manager.mark_exited(old, Some(1));
        assert_eq!(manager.snapshot().pid, Some(2));
        assert_eq!(manager.begin_stop(new).unwrap(), Some(2));
    }

    #[tokio::test]
    async fn stop_signal_is_not_lost_before_supervisor_waits() {
        let manager = NeoRFGameManager::new();
        let id = manager.begin_start("a", "test-stop-signal").unwrap();
        let stop = manager.mark_running(id, 33).unwrap().stop;
        manager.begin_stop_current().unwrap();
        tokio::time::timeout(Duration::from_secs(1), stop.notified())
            .await
            .expect("a stop request must be remembered");
    }

    #[test]
    fn log_ring_is_bounded_and_reports_reset_for_a_new_session() {
        let manager = NeoRFGameManager::new();
        let id = manager.begin_start("a", "test-log-ring").unwrap();
        for index in 0..(NEORF_LOG_RING_LIMIT + 5) {
            manager.append_log(id, &format!("line-{index}"));
        }
        let page = manager.log_page(0, 5000);
        assert_eq!(page.lines.len(), NEORF_LOG_RING_LIMIT);
        assert_eq!(page.lines[0], "line-5");
        let next = manager.log_page(0, 1);
        assert_eq!(next.next_offset, 6);
        manager.fail_start(id, "test finished".to_owned());
        let next_session = manager.begin_start("a", "test-log-ring").unwrap();
        manager.fail_start(next_session, "stop".to_owned());
        let reset = manager.log_page(5000, 20);
        assert!(reset.reset);
        assert_eq!(reset.session_id, next_session);
    }

    #[cfg(windows)]
    #[test]
    fn game_log_handle_is_released_after_exit() {
        let root = std::env::temp_dir().join(format!(
            "neorf-log-handle-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let instance = root.join("instance");
        std::fs::create_dir_all(&instance).unwrap();
        let manager = NeoRFGameManager::new();
        let id = manager.begin_start("a", "test-log-handle").unwrap();
        manager.mark_running(id, 42).unwrap();
        manager.mark_ready(id);
        manager.attach_log(id, instance.join("latest.log"));
        manager.append_log(id, "line");
        let staged = root.join("staged");
        assert!(std::fs::rename(&instance, &staged).is_err());
        manager.mark_exited(id, Some(0));
        assert!(std::fs::rename(&instance, &staged).is_ok());
        let _ = std::fs::remove_dir_all(root);
    }
}
