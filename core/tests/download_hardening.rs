use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use neorf_core::foundation::hash::neorf_sha1_bytes;
use neorf_core::network::{
    NeoRFDownloadItem, NeoRFDownloader, NeoRFError, NeoRFHttpClient, NeoRFProgress,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

fn temp_dir(label: &str) -> PathBuf {
    static NEORF_NEXT: AtomicUsize = AtomicUsize::new(1);
    let dir = std::env::temp_dir().join(format!(
        "neorf-download-{label}-{}-{}",
        std::process::id(),
        NEORF_NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample_body(length: usize) -> Vec<u8> {
    (0..length)
        .map(|index| ((index * 37 + 11) % 251) as u8)
        .collect()
}

fn item(url: String, path: PathBuf, body: &[u8]) -> NeoRFDownloadItem {
    NeoRFDownloadItem {
        url,
        path,
        sha1: Some(neorf_sha1_bytes(body)),
        size: Some(body.len() as u64),
        executable: false,
        label: "payload".to_owned(),
        alternates: Vec::new(),
    }
}

async fn read_head(stream: &mut TcpStream) -> String {
    let mut request = Vec::new();
    let mut buffer = [0u8; 1024];
    loop {
        let count = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut buffer))
            .await
            .expect("request timed out")
            .unwrap();
        assert!(count > 0);
        request.extend_from_slice(&buffer[..count]);
        if request.windows(4).any(|window| window == b"\r\n\r\n") {
            return String::from_utf8_lossy(&request).to_ascii_lowercase();
        }
    }
}

async fn accept(listener: &TcpListener) -> TcpStream {
    tokio::time::timeout(Duration::from_secs(10), listener.accept())
        .await
        .expect("connection timed out")
        .unwrap()
        .0
}

async fn send_partial(stream: &mut TcpStream, body: &[u8], etag: &str, length: usize) {
    let headers = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nETag: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
        body.len(),
        etag
    );
    stream.write_all(headers.as_bytes()).await.unwrap();
    stream.write_all(&body[..length]).await.unwrap();
    stream.flush().await.unwrap();
    stream.shutdown().await.unwrap();
}

async fn send_rest(stream: &mut TcpStream, body: &[u8], start: usize, etag: &str) {
    let headers = format!(
        "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\nETag: {}\r\nConnection: close\r\n\r\n",
        start,
        body.len() - 1,
        body.len(),
        body.len() - start,
        etag
    );
    stream.write_all(headers.as_bytes()).await.unwrap();
    stream.write_all(&body[start..]).await.unwrap();
    stream.flush().await.unwrap();
}

#[tokio::test]
async fn resumes_a_truncated_body_with_range_and_if_range() {
    let body = sample_body(96 * 1024);
    let first = 16 * 1024;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let expected = body.clone();
    let server = tokio::spawn(async move {
        let mut first_stream = accept(&listener).await;
        let first_request = read_head(&mut first_stream).await;
        assert!(!first_request.contains("\r\nrange:"));
        send_partial(&mut first_stream, &expected, "\"v1\"", first).await;
        let mut second_stream = accept(&listener).await;
        let second_request = read_head(&mut second_stream).await;
        assert!(second_request.contains(&format!("\r\nrange: bytes={first}-")));
        assert!(second_request.contains("\r\nif-range: \"v1\""));
        send_rest(&mut second_stream, &expected, first, "\"v1\"").await;
    });
    let dir = temp_dir("range-resume");
    let path = dir.join("payload.bin");
    let progress = Arc::new(std::sync::Mutex::new(Vec::<NeoRFProgress>::new()));
    let captured = progress.clone();
    let downloader = NeoRFDownloader::new(NeoRFHttpClient::new().unwrap(), 1);
    let mut request = item(
        format!("http://127.0.0.1:{port}/payload.bin"),
        path.clone(),
        &body,
    );
    request.size = None;
    let result = downloader
        .download_all(
            vec![request],
            Arc::new(move |snapshot| captured.lock().unwrap().push(snapshot.clone())),
        )
        .await;
    result.unwrap();
    server.await.unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), body);
    assert!(!dir.join(".neorf-parts").exists());
    let last = progress.lock().unwrap().last().cloned().unwrap();
    assert_eq!(last.downloaded, body.len() as u64);
    assert_eq!(last.total, body.len() as u64);
    assert_eq!(last.files_done, 1);
    assert_eq!(last.files_total, 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn saved_range_state_survives_a_new_download_call() {
    let body = sample_body(48 * 1024);
    let first = 8 * 1024;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let expected = body.clone();
    let server = tokio::spawn(async move {
        for _ in 0..4 {
            let mut stream = accept(&listener).await;
            read_head(&mut stream).await;
            send_partial(&mut stream, &expected, "\"v1\"", first).await;
        }
        let mut stream = accept(&listener).await;
        let request = read_head(&mut stream).await;
        assert!(request.contains(&format!("\r\nrange: bytes={first}-")));
        send_rest(&mut stream, &expected, first, "\"v1\"").await;
    });
    let dir = temp_dir("persistent-range");
    let path = dir.join("payload.bin");
    let url = format!("http://127.0.0.1:{port}/payload.bin");
    let first_engine = NeoRFDownloader::new(NeoRFHttpClient::new().unwrap(), 1);
    let first_result = tokio::time::timeout(
        Duration::from_secs(15),
        first_engine.download_all(
            vec![item(url.clone(), path.clone(), &body)],
            Arc::new(|_| {}),
        ),
    )
    .await
    .expect("first call must finish within its retry budget");
    assert!(first_result.is_err());
    assert!(!path.exists());
    assert!(dir.join(".neorf-parts").exists());
    let second_engine = NeoRFDownloader::new(NeoRFHttpClient::new().unwrap(), 1);
    second_engine
        .download_all(vec![item(url, path.clone(), &body)], Arc::new(|_| {}))
        .await
        .unwrap();
    server.await.unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), body);
    assert!(!dir.join(".neorf-parts").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_full_response_to_a_range_request_restarts_instead_of_appending() {
    let body = sample_body(64 * 1024);
    let first = 8 * 1024;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let expected = body.clone();
    let server = tokio::spawn(async move {
        let mut first_stream = accept(&listener).await;
        read_head(&mut first_stream).await;
        send_partial(&mut first_stream, &expected, "\"v1\"", first).await;
        let mut second_stream = accept(&listener).await;
        let second_request = read_head(&mut second_stream).await;
        assert!(second_request.contains("\r\nrange:"));
        let headers = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nETag: \"v2\"\r\nConnection: close\r\n\r\n",
            expected.len()
        );
        second_stream.write_all(headers.as_bytes()).await.unwrap();
        second_stream.write_all(&expected).await.unwrap();
        second_stream.flush().await.unwrap();
    });
    let dir = temp_dir("ignored-range");
    let path = dir.join("payload.bin");
    let downloader = NeoRFDownloader::new(NeoRFHttpClient::new().unwrap(), 1);
    downloader
        .download_all(
            vec![item(
                format!("http://127.0.0.1:{port}/payload.bin"),
                path.clone(),
                &body,
            )],
            Arc::new(|_| {}),
        )
        .await
        .unwrap();
    server.await.unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), body);
    assert!(!dir.join(".neorf-parts").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_checksum_failure_never_replaces_an_existing_file() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let bad = b"corrupt bytes".to_vec();
    let served = bad.clone();
    let server = tokio::spawn(async move {
        for _ in 0..16 {
            let mut stream = accept(&listener).await;
            read_head(&mut stream).await;
            let headers = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                served.len()
            );
            stream.write_all(headers.as_bytes()).await.unwrap();
            stream.write_all(&served).await.unwrap();
        }
    });
    let dir = temp_dir("keep-old");
    let path = dir.join("payload.bin");
    std::fs::write(&path, b"old working file").unwrap();
    let expected = b"expected body";
    let downloader = NeoRFDownloader::new(NeoRFHttpClient::new().unwrap(), 1);
    let result = tokio::time::timeout(
        Duration::from_secs(12),
        downloader.download_all(
            vec![item(
                format!("http://127.0.0.1:{port}/payload.bin"),
                path.clone(),
                expected,
            )],
            Arc::new(|_| {}),
        ),
    )
    .await
    .expect("checksum retries must be bounded");
    let error = result.unwrap_err().to_string();
    assert!(error.contains("SHA-1 mismatch"), "{error}");
    assert_eq!(std::fs::read(&path).unwrap(), b"old working file");
    assert!(!dir.join(".neorf-parts").exists());
    server.abort();
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn two_jobs_for_one_target_only_fetch_it_once() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let body = sample_body(32 * 1024);
    let expected = body.clone();
    let requests = Arc::new(AtomicUsize::new(0));
    let count = requests.clone();
    let server = tokio::spawn(async move {
        let mut stream = accept(&listener).await;
        count.fetch_add(1, Ordering::Relaxed);
        read_head(&mut stream).await;
        let headers = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            expected.len()
        );
        stream.write_all(headers.as_bytes()).await.unwrap();
        for chunk in expected.chunks(2048) {
            stream.write_all(chunk).await.unwrap();
            stream.flush().await.unwrap();
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    });
    let root = temp_dir("single-flight");
    let path = root.join("shared.bin");
    let http = NeoRFHttpClient::new().unwrap();
    let one = NeoRFDownloader::new(http.clone(), 2).with_root(root.clone());
    let two = NeoRFDownloader::new(http, 2).with_root(root.clone());
    let request = item(
        format!("http://127.0.0.1:{port}/shared.bin"),
        path.clone(),
        &body,
    );
    let first_request = request.clone();
    let first = tokio::spawn(async move {
        one.download_all(vec![first_request], Arc::new(|_| {}))
            .await
    });
    let second =
        tokio::spawn(async move { two.download_all(vec![request], Arc::new(|_| {})).await });
    first.await.unwrap().unwrap();
    second.await.unwrap().unwrap();
    server.await.unwrap();
    assert_eq!(requests.load(Ordering::Relaxed), 1);
    assert_eq!(std::fs::read(&path).unwrap(), body);
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_verified_download_is_reused_by_another_target_in_the_same_root() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let body = sample_body(24 * 1024);
    let expected = body.clone();
    let server = tokio::spawn(async move {
        let mut stream = accept(&listener).await;
        read_head(&mut stream).await;
        let headers = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            expected.len()
        );
        stream.write_all(headers.as_bytes()).await.unwrap();
        stream.write_all(&expected).await.unwrap();
    });
    let root = temp_dir("cache-reuse");
    let first_path = root.join("first").join("payload.bin");
    let second_path = root.join("second").join("payload.bin");
    let http = NeoRFHttpClient::new().unwrap();
    let url = format!("http://127.0.0.1:{port}/payload.bin");
    let downloader = NeoRFDownloader::new(http.clone(), 1).with_root(root.clone());
    downloader
        .download_all(
            vec![item(url.clone(), first_path.clone(), &body)],
            Arc::new(|_| {}),
        )
        .await
        .unwrap();
    server.await.unwrap();
    let next = NeoRFDownloader::new(http, 1).with_root(root.clone());
    next.download_all(
        vec![item(url, second_path.clone(), &body)],
        Arc::new(|_| {}),
    )
    .await
    .unwrap();
    assert_eq!(std::fs::read(&first_path).unwrap(), body);
    assert_eq!(std::fs::read(&second_path).unwrap(), body);
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_missing_file_is_not_retried_as_a_transient_error() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let requests = Arc::new(AtomicUsize::new(0));
    let count = requests.clone();
    let server = tokio::spawn(async move {
        for _ in 0..16 {
            let mut stream = accept(&listener).await;
            count.fetch_add(1, Ordering::Relaxed);
            read_head(&mut stream).await;
            stream
                .write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .await
                .unwrap();
        }
    });
    let dir = temp_dir("permanent-404");
    let body = sample_body(1024);
    let downloader = NeoRFDownloader::new(NeoRFHttpClient::new().unwrap(), 1);
    let result = downloader
        .download_all(
            vec![item(
                format!("http://127.0.0.1:{port}/missing.bin"),
                dir.join("missing.bin"),
                &body,
            )],
            Arc::new(|_| {}),
        )
        .await;
    assert!(result.is_err());
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(requests.load(Ordering::Relaxed), 1);
    server.abort();
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn an_invalid_partial_response_is_discarded_and_the_file_restarts() {
    let body = sample_body(48 * 1024);
    let first = 8 * 1024;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let expected = body.clone();
    let server = tokio::spawn(async move {
        let mut initial = accept(&listener).await;
        read_head(&mut initial).await;
        send_partial(&mut initial, &expected, "\"v1\"", first).await;
        let mut bad = accept(&listener).await;
        let bad_request = read_head(&mut bad).await;
        assert!(bad_request.contains("\r\nrange:"));
        let headers = format!(
            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-{}/{}\r\nContent-Length: {}\r\nETag: \"v1\"\r\nConnection: close\r\n\r\n",
            expected.len() - 1,
            expected.len(),
            expected.len()
        );
        bad.write_all(headers.as_bytes()).await.unwrap();
        bad.write_all(&expected).await.unwrap();
        let mut fresh = accept(&listener).await;
        let fresh_request = read_head(&mut fresh).await;
        assert!(!fresh_request.contains("\r\nrange:"));
        let headers = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nETag: \"v1\"\r\nConnection: close\r\n\r\n",
            expected.len()
        );
        fresh.write_all(headers.as_bytes()).await.unwrap();
        fresh.write_all(&expected).await.unwrap();
    });
    let dir = temp_dir("bad-range");
    let path = dir.join("payload.bin");
    let downloader = NeoRFDownloader::new(NeoRFHttpClient::new().unwrap(), 1);
    downloader
        .download_all(
            vec![item(
                format!("http://127.0.0.1:{port}/payload.bin"),
                path.clone(),
                &body,
            )],
            Arc::new(|_| {}),
        )
        .await
        .unwrap();
    server.await.unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), body);
    assert!(!dir.join(".neorf-parts").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn retry_after_is_respected_when_no_other_source_is_available() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let body = sample_body(4096);
    let expected = body.clone();
    let requests = Arc::new(AtomicUsize::new(0));
    let count = requests.clone();
    let server = tokio::spawn(async move {
        let mut limited = accept(&listener).await;
        count.fetch_add(1, Ordering::Relaxed);
        read_head(&mut limited).await;
        limited
            .write_all(
                b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .await
            .unwrap();
        let mut good = accept(&listener).await;
        count.fetch_add(1, Ordering::Relaxed);
        read_head(&mut good).await;
        let headers = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            expected.len()
        );
        good.write_all(headers.as_bytes()).await.unwrap();
        good.write_all(&expected).await.unwrap();
    });
    let dir = temp_dir("retry-after");
    let path = dir.join("payload.bin");
    let started = std::time::Instant::now();
    let downloader = NeoRFDownloader::new(NeoRFHttpClient::new().unwrap(), 1);
    downloader
        .download_all(
            vec![item(
                format!("http://127.0.0.1:{port}/payload.bin"),
                path.clone(),
                &body,
            )],
            Arc::new(|_| {}),
        )
        .await
        .unwrap();
    server.await.unwrap();
    assert!(started.elapsed() >= Duration::from_millis(900));
    assert_eq!(requests.load(Ordering::Relaxed), 2);
    assert_eq!(std::fs::read(&path).unwrap(), body);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_target_outside_the_game_root_is_rejected_before_network_access() {
    let root = temp_dir("contained-root");
    let outside = root
        .parent()
        .unwrap()
        .join(format!("neorf-outside-{}.bin", std::process::id()));
    let _ = std::fs::remove_file(&outside);
    let body = sample_body(1024);
    let downloader =
        NeoRFDownloader::new(NeoRFHttpClient::new().unwrap(), 1).with_root(root.clone());
    let result = downloader
        .download_all(
            vec![item(
                "http://127.0.0.1:1/never".to_owned(),
                outside.clone(),
                &body,
            )],
            Arc::new(|_| {}),
        )
        .await;
    assert!(matches!(result, Err(NeoRFError::Invalid { .. })));
    assert!(!outside.exists());
    let _ = std::fs::remove_dir_all(root);
}
