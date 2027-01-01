use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use neorf_core::network::{NeoRFDownloadItem, NeoRFDownloader, NeoRFHttpClient};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Notify;

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "neorf-core-recovery-{label}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

async fn read_request(socket: &mut tokio::net::TcpStream) -> String {
    let mut request = Vec::new();
    let mut buf = [0u8; 1024];
    loop {
        let n = socket.read(&mut buf).await.unwrap();
        request.extend_from_slice(&buf[..n]);
        if request.windows(4).any(|w| w == b"\r\n\r\n") {
            return String::from_utf8_lossy(&request).into_owned();
        }
    }
}

async fn read_request_head(socket: &mut tokio::net::TcpStream) -> String {
    let mut request = Vec::new();
    let mut buf = [0u8; 1024];
    loop {
        let n = socket.read(&mut buf).await.unwrap();
        request.extend_from_slice(&buf[..n]);
        if request.windows(4).any(|w| w == b"\r\n\r\n") {
            return String::from_utf8_lossy(&request).into_owned();
        }
    }
}

async fn bind_http(
    status: &'static str,
    body: &'static [u8],
) -> (u16, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let _ = read_request_head(&mut socket).await;
            let header = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = socket.write_all(header.as_bytes()).await;
            let _ = socket.write_all(body).await;
        }
    });
    (port, handle)
}

/// A rate-limited primary must switch to the working alternate in well under
/// a second, instead of sleeping for the old fixed 2-second throttle backoff.
#[tokio::test]
async fn throttled_primary_switches_to_alternate_without_waiting_for_cooldown() {
    let (limited, limited_server) = bind_http("429 Too Many Requests", b"slow down").await;
    let (good, good_server) = bind_http("200 OK", b"this came from the alternate").await;
    let dir = temp_dir("throttled-switch");
    let path = dir.join("switched.bin");
    let item = NeoRFDownloadItem {
        url: format!("http://127.0.0.1:{limited}/file.bin"),
        path: path.clone(),
        sha1: None,
        size: Some(28),
        executable: false,
        label: "switched".into(),
        alternates: vec![format!("http://127.0.0.1:{good}/file.bin")],
    };
    let started = Instant::now();
    let downloader = NeoRFDownloader::new(NeoRFHttpClient::new().unwrap(), 1);
    downloader
        .download_all(vec![item], Arc::new(|_| {}))
        .await
        .expect("alternate should be used immediately");
    let elapsed = started.elapsed();
    assert_eq!(
        std::fs::read(&path).unwrap(),
        b"this came from the alternate"
    );
    assert!(
        elapsed < Duration::from_millis(1800),
        "429 switched too slowly: {elapsed:?}"
    );
    limited_server.abort();
    good_server.abort();
    let _ = std::fs::remove_dir_all(dir);
}

/// Accepts a connection and never returns a response header. This is the
/// stalled connection that kept a download slot occupied indefinitely.
#[tokio::test]
async fn silent_server_does_not_hang_forever() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let _ = read_request(&mut socket).await;
        // Hold without responding until the client drops the stream after
        // its read timeout.
        let mut sink = [0u8; 1];
        let _ = socket.read(&mut sink).await;
    });
    let dir = temp_dir("silent");
    let item = NeoRFDownloadItem {
        url: format!("http://127.0.0.1:{port}/silent.bin"),
        path: dir.join("silent.bin"),
        sha1: None,
        size: Some(1024),
        executable: false,
        label: "silent".into(),
        alternates: Vec::new(),
    };
    let started = Instant::now();
    let cancel = neorf_core::foundation::cancel::NeoRFCancelToken::new();
    let downloader =
        NeoRFDownloader::new(NeoRFHttpClient::new().unwrap(), 1).with_cancel(cancel.clone());
    let task =
        tokio::spawn(async move { downloader.download_all(vec![item], Arc::new(|_| {})).await });
    // The retry/backoff loop should report failure rather than hang. Do not
    // assume a fixed configured timeout here; require reasonable progress.
    let result = tokio::time::timeout(Duration::from_secs(80), task).await;
    if result.is_err() {
        cancel.cancel();
    }
    let joined = result.expect("stalled server must time out and fail, not hang");
    assert!(joined.unwrap().is_err(), "silent server must not succeed");
    assert!(started.elapsed() >= Duration::from_secs(10));
    assert!(!dir.join("silent.bin").exists());
    assert!(!dir.join("silent.bin.neorf-part").exists());
    let _ = server.await;
    let _ = std::fs::remove_dir_all(dir);
}

/// First response stalls in the middle of the body. The retry must switch to
/// the alternate server, discard counters from the failed attempt, and commit
/// the complete file atomically from the second response.
#[tokio::test]
async fn stalled_body_retries_on_alternate_and_commits_success() {
    let body = vec![b'a'; 2048];
    let stalled = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let stalled_port = stalled.local_addr().unwrap().port();
    let good = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let good_port = good.local_addr().unwrap().port();
    let notify = Arc::new(Notify::new());
    let notify_task = notify.clone();
    let body_for_task = body.clone();
    let body_for_bad = body.clone();

    let bad_server = tokio::spawn(async move {
        let (mut socket, _) = stalled.accept().await.unwrap();
        let _ = read_request(&mut socket).await;
        let headers = "HTTP/1.1 200 OK\r\nContent-Length: 2048\r\nConnection: close\r\n\r\n";
        socket.write_all(headers.as_bytes()).await.unwrap();
        socket.write_all(&body_for_bad[..128]).await.unwrap();
        socket.flush().await.unwrap();
        notify_task.notify_one();
        let mut sink = [0u8; 1];
        let _ = socket.read(&mut sink).await;
    });
    let good_server = tokio::spawn(async move {
        let (mut socket, _) = good.accept().await.unwrap();
        let request = read_request(&mut socket).await;
        assert!(
            request.starts_with("GET /recovered.bin"),
            "retry must use the alternate URL path"
        );
        let headers = "HTTP/1.1 200 OK\r\nContent-Length: 2048\r\nConnection: close\r\n\r\n";
        socket.write_all(headers.as_bytes()).await.unwrap();
        socket.write_all(&body_for_task).await.unwrap();
        socket.flush().await.unwrap();
    });

    let dir = temp_dir("alternate");
    let path = dir.join("recovered.bin");
    let item = NeoRFDownloadItem {
        url: format!("http://127.0.0.1:{stalled_port}/slow.bin"),
        path: path.clone(),
        sha1: None,
        size: Some(2048),
        executable: false,
        label: "recovered".into(),
        alternates: vec![format!("http://127.0.0.1:{good_port}/recovered.bin")],
    };
    let progress = Arc::new(std::sync::Mutex::new(Vec::new()));
    let captured = progress.clone();
    let downloader = NeoRFDownloader::new(NeoRFHttpClient::new().unwrap(), 1);
    let task = tokio::spawn(async move {
        downloader
            .download_all(
                vec![item],
                Arc::new(move |p| {
                    captured.lock().unwrap().push((
                        p.downloaded,
                        p.total,
                        p.files_done,
                        p.files_total,
                    ));
                }),
            )
            .await
    });
    tokio::time::timeout(Duration::from_secs(4), notify.notified())
        .await
        .expect("first server should deliver its partial body");
    let result = tokio::time::timeout(Duration::from_secs(35), task)
        .await
        .expect("retry on alternate server should complete")
        .unwrap();
    result.expect("alternate should recover from stall");
    assert_eq!(std::fs::read(&path).unwrap(), body);
    assert!(!dir.join("recovered.bin.neorf-part").exists());
    assert_eq!(
        progress.lock().unwrap().last().copied(),
        Some((2048, 2048, 1, 1))
    );
    let _ = bad_server.await;
    let _ = good_server.await;
    let _ = std::fs::remove_dir_all(dir);
}
