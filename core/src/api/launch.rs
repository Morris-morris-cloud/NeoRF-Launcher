use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::foundation::cancel::NeoRFCancelToken;
use crate::foundation::events::NeoRFEvent;
use crate::launcher::NeoRFLaunch;
use flutter_rust_bridge::frb;
use serde::{Deserialize, Serialize};

use super::types::*;
use crate::frb_generated::StreamSink;
use crate::neorf::core_adapter;

static NEORF_ACTIVE_DOWNLOADS: OnceLock<Mutex<HashMap<u32, NeoRFCancelToken>>> = OnceLock::new();
static NEORF_NEXT_DOWNLOAD_ID: AtomicU32 = AtomicU32::new(1);

fn neorf_active_downloads() -> &'static Mutex<HashMap<u32, NeoRFCancelToken>> {
    NEORF_ACTIVE_DOWNLOADS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Creates a cancellation handle for one download/install operation.
/// The handle is consumed by `neorf_prepare_install`, which removes it on exit.
pub fn neorf_start_download_task() -> u32 {
    loop {
        let id = NEORF_NEXT_DOWNLOAD_ID.fetch_add(1, Ordering::Relaxed);
        if id == 0 {
            continue;
        }
        let mut tasks = neorf_active_downloads()
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if tasks.contains_key(&id) {
            continue;
        }
        tasks.insert(id, NeoRFCancelToken::new());
        return id;
    }
}

/// Requests cancellation immediately. Returns false when the task already
/// finished (or the id is unknown).
pub fn neorf_cancel_download_task(task_id: u32) -> bool {
    let mut tasks = neorf_active_downloads()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    match tasks.remove(&task_id) {
        Some(task) => {
            task.cancel();
            true
        }
        None => false,
    }
}

fn neorf_translate(event: NeoRFEvent) -> NeoRFLaunchEventView {
    match event {
        NeoRFEvent::Progress {
            downloaded,
            total,
            element,
        } => NeoRFLaunchEventView::Progress {
            downloaded,
            total,
            element,
        },
        NeoRFEvent::Check {
            checked,
            total,
            element,
        } => NeoRFLaunchEventView::Check {
            checked: checked as u32,
            total: total as u32,
            element,
        },
        NeoRFEvent::Resolve { done, total } => NeoRFLaunchEventView::Resolve {
            done: done as u32,
            total: total as u32,
        },
        NeoRFEvent::Prepare(phase) => NeoRFLaunchEventView::Prepare { phase },
        NeoRFEvent::Speed(speed) => NeoRFLaunchEventView::Speed {
            bytes_per_sec: speed,
        },
        NeoRFEvent::Estimated(seconds) => NeoRFLaunchEventView::Estimated { seconds },
        NeoRFEvent::Extract(element) => NeoRFLaunchEventView::Extract { element },
        NeoRFEvent::Patch(line) => NeoRFLaunchEventView::Patch { line },
        NeoRFEvent::Error(message) => NeoRFLaunchEventView::Error { message },
    }
}

static NEORF_GAME: OnceLock<Arc<crate::neorf::game_session::NeoRFGameManager>> = OnceLock::new();

pub(crate) fn neorf_game_manager() -> Arc<crate::neorf::game_session::NeoRFGameManager> {
    NEORF_GAME
        .get_or_init(crate::neorf::game_session::NeoRFGameManager::new)
        .clone()
}

pub fn neorf_game_process_status() -> NeoRFProcessStatusView {
    neorf_game_manager().snapshot().view()
}

/// Closes the game started by this launcher window. A normal close request is
/// sent first so the game can save and shut down like clicking its window X.
/// Only this launch's own child is ever touched; no process-name scan is used.
/// The returned state is authoritative: while `stopping` is true the process
/// has not exited yet.
pub async fn neorf_stop_game() -> Result<NeoRFProcessStatusView, String> {
    let manager = neorf_game_manager();
    let (session, _pid) = manager.begin_stop_current()?;
    // The supervisor performs the close and reports the real exit. Wait a
    // bounded time for that confirmation so the caller gets the next state;
    // a timeout is not treated as exited - `stopping` stays true and polling
    // remains active.
    let _ = manager
        .wait_until_exited(session, std::time::Duration::from_secs(20))
        .await;
    Ok(manager.snapshot().view())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NeoRFLaunchStreamEvent {
    Event { event: NeoRFLaunchEventView },
    Completed { handle: NeoRFLaunchHandleView },
    Failed { message: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NeoRFInstallerStreamEvent {
    Event { event: NeoRFLaunchEventView },
    Completed { message: String },
    Failed { message: String },
}

pub async fn neorf_launch_game(
    options: NeoRFLaunchOptionsView,
    account_json: String,
    sink: StreamSink<NeoRFLaunchEventView>,
) -> Result<NeoRFLaunchHandleView, String> {
    let sink_for_events = sink.clone();
    let events: NeoRFLaunchEventSink = Arc::new(move |event| {
        let _ = sink_for_events.add(event);
    });
    neorf_launch_game_with_events(options, account_json, events).await
}

pub async fn neorf_launch_game_stream(
    options: NeoRFLaunchOptionsView,
    account_json: String,
    sink: StreamSink<NeoRFLaunchStreamEvent>,
) {
    let event_sink = sink.clone();
    let events: NeoRFLaunchEventSink = Arc::new(move |event| {
        let _ = event_sink.add(NeoRFLaunchStreamEvent::Event { event });
    });
    let result = neorf_launch_game_with_events(options, account_json, events).await;
    let _ = sink.add(match result {
        Ok(handle) => NeoRFLaunchStreamEvent::Completed { handle },
        Err(message) => NeoRFLaunchStreamEvent::Failed { message },
    });
}

#[frb(ignore)]
pub async fn neorf_launch_game_plain(
    options: NeoRFLaunchOptionsView,
    account_json: String,
) -> Result<NeoRFLaunchHandleView, String> {
    neorf_launch_game_with_events(options, account_json, Arc::new(|_| {})).await
}

type NeoRFLaunchEventSink = Arc<dyn Fn(NeoRFLaunchEventView) + Send + Sync>;

fn neorf_validate_instance_binding(options: &NeoRFLaunchOptionsView) -> Result<(), String> {
    let Some(instance) = options
        .instance
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return Ok(());
    };
    let mut parts = std::path::Path::new(instance).components();
    if !matches!(parts.next(), Some(std::path::Component::Normal(_))) || parts.next().is_some() {
        return Err("实例标识不安全".to_owned());
    }
    let metadata_path = std::path::PathBuf::from(options.root.trim())
        .join("instances")
        .join(instance)
        .join(".neorf")
        .join("instance.json");
    let raw = std::fs::read_to_string(&metadata_path)
        .map_err(|_| "找不到当前实例的安装记录，请重新选择实例".to_owned())?;
    let metadata: serde_json::Value =
        serde_json::from_str(&raw).map_err(|_| "当前实例记录已损坏".to_owned())?;
    if metadata.get("id").and_then(serde_json::Value::as_str) != Some(instance)
        || metadata.get("version").and_then(serde_json::Value::as_str)
            != Some(options.version.as_str())
    {
        return Err("实例记录与所选版本不一致，请重新选择实例后再启动".to_owned());
    }
    Ok(())
}

async fn neorf_launch_game_with_events(
    options: NeoRFLaunchOptionsView,
    account_json: String,
    sink: NeoRFLaunchEventSink,
) -> Result<NeoRFLaunchHandleView, String> {
    neorf_validate_instance_binding(&options)?;
    let manager = neorf_game_manager();
    let lock_key = format!(
        "{}|{}|{}",
        options.root.trim().to_ascii_lowercase(),
        options
            .instance
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase(),
        options.version.trim()
    );
    let instance_id = options
        .instance
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| options.version.clone());
    let session = manager.begin_start(&instance_id, &lock_key)?;
    let result = neorf_launch_session(&manager, session, options, account_json, sink).await;
    if result.is_err() {
        let message = result
            .as_ref()
            .err()
            .cloned()
            .unwrap_or_else(|| "启动失败".to_owned());
        manager.fail_start(session, message);
    }
    result
}

async fn neorf_launch_session(
    manager: &Arc<crate::neorf::game_session::NeoRFGameManager>,
    session: u64,
    options: NeoRFLaunchOptionsView,
    account_json: String,
    sink: NeoRFLaunchEventSink,
) -> Result<NeoRFLaunchHandleView, String> {
    let account = crate::api::accounts::neorf_prepare_account_for_launch(
        core_adapter::neorf_parse_account(&account_json)?,
    )
    .await?;
    let refreshed = crate::api::accounts::neorf_to_view(core_adapter::neorf_snapshot(&account));
    if refreshed.json != account_json {
        sink(NeoRFLaunchEventView::AccountUpdated { account: refreshed });
    }
    let core_options = options.to_core();
    if account.kind() == crate::authenticator::NeoRFAccountType::Authlib {
        crate::authenticator::authlib_injector::neorf_ensure_authlib_injector(&core_options.root)
            .await
            .map_err(|error| error.to_string())?;
    }
    let cancel = manager
        .cancel_token(session)
        .ok_or_else(|| "启动会话已失效".to_owned())?;
    let launch = NeoRFLaunch::new(core_options, account)
        .map_err(|e| e.to_string())?
        .with_cancel(cancel.clone());

    let sink_for_events = sink.clone();
    let manager_for_events = manager.clone();
    let launch = launch.with_events(Arc::new(move |event: NeoRFEvent| {
        let view = neorf_translate(event);
        if let Some(stage) = neorf_stage_from_event(&view) {
            manager_for_events.set_stage(session, stage);
        }
        sink_for_events(view);
    }));

    let prepared = tokio::select! {
        biased;
        _ = cancel.cancelled() => return Err("已取消启动".to_owned()),
        result = launch.prepare() => result.map_err(|e| e.to_string())?,
    };
    let plan = launch.plan(&prepared).map_err(|e| e.to_string())?;
    let _ = launch.mark_installed(&prepared);

    if cancel.is_cancelled() {
        return Err("已取消启动".to_owned());
    }
    manager.set_stage(session, "创建游戏进程");
    let working_dir = plan.working_dir.display().to_string();
    let main_class = plan.main_class.clone();

    let mut child = launch.spawn_captured(&plan).map_err(|e| e.to_string())?;
    let pid = child.id().unwrap_or(0);
    let Some(registration) = manager.mark_running(session, pid) else {
        let _ = child.start_kill();
        return Err("启动状态已失效，请重试".to_owned());
    };
    let log_path = plan.working_dir.join("logs").join(format!(
        "neorf-{}-{}.log",
        session,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
    ));
    let secrets = launch.secrets();
    manager.set_secrets(secrets.clone());
    manager.attach_log(session, log_path.clone());
    manager.append_log(
        session,
        &format!(
            "[NeoRF] 启动游戏进程 PID {pid}，工作目录 {working_dir}，日志 {}",
            log_path.display()
        ),
    );
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    crate::neorf::game_process::neorf_spawn_supervisor(
        manager.clone(),
        session,
        pid,
        child,
        registration,
        stdout,
        stderr,
    );

    let command = neorf_redacted_command(&plan.java, &plan.args, &secrets);

    Ok(NeoRFLaunchHandleView {
        pid,
        command,
        working_dir,
        main_class,
    })
}

pub fn neorf_game_logs(since: u64, limit: u32) -> NeoRFGameLogPage {
    neorf_game_manager().log_page(since, limit)
}

fn neorf_stage_from_event(event: &NeoRFLaunchEventView) -> Option<&'static str> {
    match event {
        NeoRFLaunchEventView::AccountUpdated { .. } => None,
        NeoRFLaunchEventView::Progress { .. } => Some("下载所需文件"),
        NeoRFLaunchEventView::Check { .. } => Some("校验游戏文件"),
        NeoRFLaunchEventView::Resolve { .. } => Some("安装加载器"),
        NeoRFLaunchEventView::Extract { .. } => Some("解压运行文件"),
        NeoRFLaunchEventView::Patch { .. } => Some("执行加载器补丁"),
        NeoRFLaunchEventView::Prepare { phase } => Some(match phase.as_str() {
            "download" => "下载所需文件",
            "install-loader" => "安装加载器",
            "launch" => "准备启动",
            _ => "准备启动",
        }),
        NeoRFLaunchEventView::Error { .. } => Some("启动失败"),
        NeoRFLaunchEventView::Speed { .. } | NeoRFLaunchEventView::Estimated { .. } => None,
    }
}

pub async fn neorf_prepare_install(
    options: NeoRFLaunchOptionsView,
    account_json: String,
    task_id: u32,
    sink: StreamSink<NeoRFLaunchEventView>,
) -> Result<String, String> {
    let event_sink = sink.clone();
    let events: NeoRFLaunchEventSink = Arc::new(move |event| {
        let _ = event_sink.add(event);
    });
    neorf_prepare_install_with_events(options, account_json, task_id, events).await
}

pub async fn neorf_prepare_install_stream(
    options: NeoRFLaunchOptionsView,
    account_json: String,
    task_id: u32,
    sink: StreamSink<NeoRFInstallerStreamEvent>,
) {
    let event_sink = sink.clone();
    let events: NeoRFLaunchEventSink = Arc::new(move |event| {
        let _ = event_sink.add(NeoRFInstallerStreamEvent::Event { event });
    });
    let result = neorf_prepare_install_with_events(options, account_json, task_id, events).await;
    let _ = sink.add(match result {
        Ok(message) => NeoRFInstallerStreamEvent::Completed { message },
        Err(message) => NeoRFInstallerStreamEvent::Failed { message },
    });
}

async fn neorf_prepare_install_with_events(
    options: NeoRFLaunchOptionsView,
    account_json: String,
    task_id: u32,
    events: NeoRFLaunchEventSink,
) -> Result<String, String> {
    neorf_validate_instance_binding(&options)?;
    let token = neorf_active_downloads()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(&task_id)
        .cloned()
        .ok_or_else(|| "下载任务不存在或已结束".to_owned())?;

    let prepared_result = async {
        let core_options = options.to_core();
        let launch = if account_json.trim().is_empty() {
            NeoRFLaunch::without_account(core_options).map_err(|e| e.to_string())?
        } else {
            let account = core_adapter::neorf_parse_account(&account_json)?;
            NeoRFLaunch::new(core_options, account).map_err(|e| e.to_string())?
        };

        let sink_for_events = events.clone();
        let launch =
            launch
                .with_cancel(token.clone())
                .with_events(Arc::new(move |event: NeoRFEvent| {
                    sink_for_events(neorf_translate(event));
                }));

        let prepared = launch.prepare().await.map_err(|e| e.to_string())?;
        Ok::<_, String>((launch, prepared))
    }
    .await;

    let result = match prepared_result {
        Ok((launch, prepared)) => {
            // Finalize under the same lock used by neorf_cancel_download_task. A
            // cancel either wins and reports cancellation, or the task is
            // already removed and cancel reports false. An installed marker
            // is therefore never written for a cancelled operation.
            let completed = {
                let mut tasks = neorf_active_downloads()
                    .lock()
                    .unwrap_or_else(|error| error.into_inner());
                match tasks.get(&task_id) {
                    Some(task) if !task.is_cancelled() => {
                        tasks.remove(&task_id);
                        true
                    }
                    _ => false,
                }
            };
            if completed {
                launch
                    .mark_installed(&prepared)
                    .map_err(|e| e.to_string())?;
                Ok(format!(
                    "准备完成：版本 {}，Java {}，待下载文件数 {}",
                    prepared.version.id,
                    prepared.java.display(),
                    prepared.files.downloads.len()
                ))
            } else {
                Err("下载已取消".to_owned())
            }
        }
        Err(error) => Err(error),
    };
    neorf_active_downloads()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .remove(&task_id);
    if token.is_cancelled() {
        return Err("下载已取消".to_owned());
    }
    result
}

pub async fn neorf_build_command_line(
    options: NeoRFLaunchOptionsView,
    account_json: String,
) -> Result<Vec<String>, String> {
    neorf_validate_instance_binding(&options)?;
    let core_options = options.to_core();
    let account = core_adapter::neorf_parse_account(&account_json)?;
    let launch = NeoRFLaunch::new(core_options, account).map_err(|e| e.to_string())?;
    let plan = launch.preview_plan().map_err(|e| e.to_string())?;
    Ok(neorf_redacted_command(
        &plan.java,
        &plan.args,
        &launch.secrets(),
    ))
}

fn neorf_redacted_command(
    java: &std::path::Path,
    args: &[String],
    secrets: &[String],
) -> Vec<String> {
    let mut command = Vec::with_capacity(args.len() + 1);
    command.push(java.display().to_string());
    command.extend(args.iter().map(|arg| {
        let mut value = arg.clone();
        for secret in secrets.iter().filter(|secret| !secret.is_empty()) {
            value = value.replace(secret, "***");
        }
        value
    }));
    command
}

#[cfg(test)]
mod preview_tests {
    use super::*;

    #[test]
    fn command_redaction_removes_every_sensitive_argument_value() {
        let args = vec![
            "--accessToken".to_owned(),
            "access-secret".to_owned(),
            "--uuid".to_owned(),
            "uuid-secret".to_owned(),
        ];
        let command = neorf_redacted_command(
            std::path::Path::new("java"),
            &args,
            &["access-secret".to_owned(), "uuid-secret".to_owned()],
        );
        assert_eq!(
            command,
            vec!["java", "--accessToken", "***", "--uuid", "***"]
        );
    }
}

#[frb(ignore)]
pub fn neorf_noop() {}

#[cfg(test)]
mod lifecycle_live_tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    #[ignore = "requires a prepared isolated Minecraft installation"]
    async fn live_minecraft_starts_reaches_running_and_exits_cleanly() {
        let root = std::env::var("NEORF_LIVE_GAME_ROOT")
            .expect("set NEORF_LIVE_GAME_ROOT to an isolated prepared game directory");
        let version =
            std::env::var("NEORF_LIVE_GAME_VERSION").unwrap_or_else(|_| "26.3".to_owned());
        let loader_build =
            std::env::var("NEORF_LIVE_LOADER_BUILD").unwrap_or_else(|_| "0.20.1".to_owned());
        let instance = std::env::var("NEORF_LIVE_INSTANCE_ID")
            .ok()
            .filter(|value| !value.trim().is_empty());
        let account = crate::api::accounts::neorf_offline_account("NeoRFTest".to_owned()).unwrap();
        let options = NeoRFLaunchOptionsView {
            root,
            version,
            instance,
            url: None,
            loader_kind: Some(NeoRFLoaderKindView::Fabric),
            loader_build,
            loader_path: "./loader".to_owned(),
            loader_enable: true,
            mcp: None,
            verify: false,
            ignored: Vec::new(),
            jvm_args: Vec::new(),
            game_args: Vec::new(),
            java_path: None,
            java_version: None,
            java_kind: None,
            memory_min: "512M".to_owned(),
            memory_max: "1G".to_owned(),
            screen_width: Some(854),
            screen_height: Some(480),
            fullscreen: false,
            download_concurrency: 16,
            timeout_secs: 15,
            intel_enabled_mac: false,
            ignore_log4j: false,
            bypass_offline: false,
            detached: false,
            download_source: Some("auto".to_owned()),
        };
        let handle = neorf_launch_game_plain(options, account.json)
            .await
            .unwrap_or_else(|error| panic!("launch failed: {error}\n{}", recent_logs()));
        println!("live launcher PID {}", handle.pid);
        let until = Instant::now() + Duration::from_secs(120);
        let mut running = false;
        while Instant::now() < until {
            let status = neorf_game_process_status();
            if status.running {
                running = true;
                break;
            }
            if !status.starting && !status.stopping && status.exit_reason.is_some() {
                panic!(
                    "game exited before becoming ready: {:?} {:?}\n{}",
                    status.exit_reason,
                    status.exit_code,
                    recent_logs()
                );
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        assert!(running, "game did not become ready:\n{}", recent_logs());
        tokio::time::sleep(Duration::from_secs(3)).await;
        let before_stop = neorf_game_process_status();
        assert!(before_stop.running, "game should stay alive after ready");
        let logs = neorf_game_logs(0, 3000).lines.join("\n");
        assert!(!logs.is_empty());
        assert!(logs.contains("Sound engine started") || logs.contains("[NeoRF]"));
        println!(
            "live game ready; log tail:\n{}",
            logs.lines()
                .rev()
                .take(8)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("\n")
        );
        let stopped = tokio::time::timeout(Duration::from_secs(25), neorf_stop_game())
            .await
            .expect("stop RPC should finish")
            .expect("stop RPC should succeed");
        println!("live stop result: {:?}", stopped.exit_reason);
        assert!(!stopped.running && !stopped.stopping);
        assert!(matches!(
            stopped.exit_reason.as_deref(),
            Some("stopped" | "force_stopped")
        ));
        let log_path = stopped.log_path.expect("log path recorded");
        assert!(std::path::Path::new(&log_path).is_file());
        let page = neorf_game_logs(0, 3000);
        assert!(!page.lines.is_empty());
    }

    fn recent_logs() -> String {
        neorf_game_logs(0, 3000)
            .lines
            .into_iter()
            .rev()
            .take(60)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n")
    }
}
