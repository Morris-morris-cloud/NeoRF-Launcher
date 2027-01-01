use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use neorf_core::foundation::cancel::NeoRFCancelToken;
use neorf_core::network::{NeoRFDownloadItem, NeoRFDownloader, NeoRFError, NeoRFHttpClient};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Notify;

fn temp_dir(label: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("neorf-core-cancel-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn item(port: u16, path: PathBuf) -> NeoRFDownloadItem {
    NeoRFDownloadItem {
        url: format!("http://127.0.0.1:{port}/slow.bin"),
        path,
        sha1: None,
        size: Some(10 * 1024 * 1024),
        executable: false,
        label: "slow".into(),
        alternates: Vec::new(),
    }
}

/// Serves headers and the first chunk, then holds the connection open until
/// the client disconnects. This models a slow download that must be aborted.
async fn start_slow_server() -> (u16, Arc<Notify>, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let sent = Arc::new(Notify::new());
    let sent_for_task = sent.clone();
    let task = tokio::spawn(async move {
        let Ok((mut socket, _)) = listener.accept().await else {
            return;
        };
        let mut request = vec![0u8; 4096];
        let _ = socket.read(&mut request).await;
        let headers = "HTTP/1.1 200 OK\r\nContent-Length: 10485760\r\nConnection: close\r\n\r\n";
        if socket.write_all(headers.as_bytes()).await.is_err() {
            return;
        }
        let _ = socket.write_all(&vec![b'x'; 64 * 1024]).await;
        let _ = socket.flush().await;
        sent_for_task.notify_one();
        // Wait for the client to close the connection.
        let mut sink = [0u8; 1];
        loop {
            match tokio::time::timeout(Duration::from_secs(10), socket.read(&mut sink)).await {
                Ok(Ok(0)) | Ok(Err(_)) | Err(_) => break,
                Ok(Ok(_)) => {}
            }
        }
    });
    (port, sent, task)
}

#[tokio::test]
async fn cancelling_a_slow_download_stops_transfer_and_removes_partial() {
    let dir = temp_dir("slow");
    let (port, sent, server) = start_slow_server().await;
    let final_path = dir.join("slow.bin");
    let staging_dir = dir.join(".neorf-parts");
    let cancel = NeoRFCancelToken::new();
    let downloader =
        NeoRFDownloader::new(NeoRFHttpClient::new().unwrap(), 1).with_cancel(cancel.clone());
    let target = final_path.clone();
    let task = tokio::spawn(async move {
        downloader
            .download_all(vec![item(port, target)], Arc::new(|_| {}))
            .await
    });

    tokio::time::timeout(Duration::from_secs(5), sent.notified())
        .await
        .expect("server should have started sending");
    // Give the client a moment to receive a chunk and create its scratch file.
    for _ in 0..50 {
        if std::fs::read_dir(&staging_dir).is_ok_and(|entries| {
            entries.flatten().any(|entry| {
                entry
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == "part")
                    && entry.metadata().is_ok_and(|metadata| metadata.len() > 0)
            })
        }) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(staging_dir.exists(), "transfer should be in progress");
    assert!(
        !final_path.exists(),
        "final destination must only be created on success"
    );

    let started = std::time::Instant::now();
    cancel.cancel();
    let result = tokio::time::timeout(Duration::from_secs(2), task)
        .await
        .expect("cancel must interrupt the transfer promptly")
        .unwrap();
    assert!(
        matches!(result, Err(NeoRFError::Cancelled)),
        "got {result:?}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "cancel took too long: {:?}",
        started.elapsed()
    );
    assert!(!final_path.exists(), "no final partial file may remain");
    assert!(!staging_dir.exists(), "scratch files must be cleaned up");
    tokio::time::timeout(Duration::from_secs(3), server)
        .await
        .expect("HTTP connection should be closed after cancellation")
        .unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn cancelling_before_start_never_touches_the_network() {
    let dir = temp_dir("before");
    let cancel = NeoRFCancelToken::new();
    cancel.cancel();
    let downloader = NeoRFDownloader::new(NeoRFHttpClient::new().unwrap(), 1).with_cancel(cancel);
    let path = dir.join("never.bin");
    let result = downloader
        .download_all(
            vec![NeoRFDownloadItem {
                url: "http://127.0.0.1:1/never.bin".into(),
                path: path.clone(),
                sha1: None,
                size: None,
                executable: false,
                label: "never".into(),
                alternates: vec![],
            }],
            Arc::new(|_| {}),
        )
        .await;
    assert!(matches!(result, Err(NeoRFError::Cancelled)));
    assert!(!path.exists());
    assert!(!dir.join("never.bin.neorf-part").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn successful_download_commits_atomically() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = vec![0u8; 4096];
        let _ = socket.read(&mut request).await;
        let body = b"hello world";
        let headers = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        socket.write_all(headers.as_bytes()).await.unwrap();
        socket.write_all(body).await.unwrap();
    });
    let dir = temp_dir("ok");
    let path = dir.join("ok.bin");
    let downloader = NeoRFDownloader::new(NeoRFHttpClient::new().unwrap(), 1);
    let result = downloader
        .download_all(
            vec![NeoRFDownloadItem {
                url: format!("http://127.0.0.1:{port}/ok.bin"),
                path: path.clone(),
                sha1: None,
                size: Some(11),
                executable: false,
                label: "ok".into(),
                alternates: vec![],
            }],
            Arc::new(|_| {}),
        )
        .await;
    result.unwrap();
    server.await.unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"hello world");
    assert!(!dir.join("ok.bin.neorf-part").exists());
    let _ = std::fs::remove_dir_all(dir);
}
