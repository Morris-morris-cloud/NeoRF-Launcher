use std::path::Path;

use crate::foundation::cancel::NeoRFCancelToken;
use crate::foundation::events::{NeoRFEvent, NeoRFEventHandler};
use crate::foundation::hash;
use crate::foundation::maven::neorf_library_path;
use crate::foundation::options::NeoRFLoaderKind;
use crate::network::{NeoRFDownloadItem, NeoRFHttpClient};
use crate::providers::fabric::{NeoRFEndpoints, NeoRFFabricMeta};

use super::source_mapper::NeoRFSourceMapper;
use super::{
    NeoRFError, NeoRFInstallConfig, NeoRFInstalledLoader, NeoRFLoaderJson, neorf_emit,
    neorf_write_version_files,
};

pub async fn neorf_install(
    http: &NeoRFHttpClient,
    config: &NeoRFInstallConfig,
    events: &NeoRFEventHandler,
    cancel: &NeoRFCancelToken,
) -> Result<NeoRFInstalledLoader, NeoRFError> {
    if cancel.is_cancelled() {
        return Err(super::NeoRFError::Cancelled);
    }
    let endpoints = NeoRFEndpoints::for_kind(config.kind)
        .ok_or_else(|| NeoRFError::Unsupported(format!("Loader {} not found", config.kind)))?;
    neorf_install_with_endpoints(http, config, events, cancel, endpoints).await
}

async fn neorf_install_with_endpoints(
    http: &NeoRFHttpClient,
    config: &NeoRFInstallConfig,
    events: &NeoRFEventHandler,
    cancel: &NeoRFCancelToken,
    endpoints: NeoRFEndpoints,
) -> Result<NeoRFInstalledLoader, NeoRFError> {
    let source = NeoRFSourceMapper::new(config.source).with_fallbacks(config.fallback_sources);
    let meta = NeoRFFabricMeta::new(http.clone(), endpoints).with_source(config.source);
    let (raw, version) = neorf_download_json(&meta, config).await?;
    let json = NeoRFLoaderJson::from_value(raw, config.loader_dir.clone())?;

    if let Some(id) = &json.id {
        neorf_write_version_files(&config.loader_dir, id, &json.raw)?;
        super::neorf_remove_client_placeholder(&config.loader_dir, id, &config.minecraft_jar)?;
    }
    neorf_download_libraries(http, config, &json, events, &source, cancel).await?;
    if cancel.is_cancelled() {
        return Err(super::NeoRFError::Cancelled);
    }
    Ok(NeoRFInstalledLoader { json, version })
}

async fn neorf_download_json(
    meta: &NeoRFFabricMeta,
    config: &NeoRFInstallConfig,
) -> Result<(serde_json::Value, String), NeoRFError> {
    let versions = meta.versions().await?;
    let label = match config.kind {
        NeoRFLoaderKind::Quilt => "QuiltMC",
        _ => "FabricMC",
    };
    if !versions
        .game
        .iter()
        .any(|game| game.version == config.minecraft_version)
    {
        return Err(NeoRFError::Unsupported(format!(
            "{label} doesn't support Minecraft {}",
            config.minecraft_version
        )));
    }
    let available: Vec<&str> = versions
        .loader
        .iter()
        .map(|loader| loader.version.as_str())
        .collect();
    let selected = match (config.kind, config.build.as_str()) {
        (NeoRFLoaderKind::Quilt, "latest") => versions.loader.first(),
        (NeoRFLoaderKind::Quilt, "recommended") => versions
            .loader
            .iter()
            .find(|loader| !loader.version.contains("beta")),
        (_, "latest" | "recommended") => versions.loader.first(),
        (_, build) => versions
            .loader
            .iter()
            .find(|loader| loader.version == build),
    };
    let Some(selected) = selected else {
        let name = match config.kind {
            NeoRFLoaderKind::Quilt => "QuiltMC Loader",
            _ => "Fabric Loader",
        };
        return Err(NeoRFError::Unsupported(format!(
            "{name} {} not found, Available builds: {}",
            config.build,
            available.join(", ")
        )));
    };
    let raw = meta
        .profile(&config.minecraft_version, &selected.version)
        .await?;
    Ok((raw, selected.version.clone()))
}

async fn neorf_download_libraries(
    http: &NeoRFHttpClient,
    config: &NeoRFInstallConfig,
    json: &NeoRFLoaderJson,
    events: &NeoRFEventHandler,
    source: &NeoRFSourceMapper,
    cancel: &NeoRFCancelToken,
) -> Result<(), NeoRFError> {
    let total = json.libraries.len();
    let mut checked = 0usize;
    let mut queue = Vec::new();
    let mut total_size = 0u64;
    neorf_emit(events, neorf_resolve(checked, total));

    for library in &json.libraries {
        if library.rules.is_some() {
            checked += 1;
            neorf_emit(events, neorf_resolve(checked, total));
            continue;
        }
        let info = neorf_library_path(&library.name, None, None);
        let file_path = config
            .loader_dir
            .join("libraries")
            .join(&info.path)
            .join(&info.name);
        let artifact_url = format!(
            "{}{}/{}",
            library.url.as_deref().unwrap_or_default(),
            info.path,
            info.name
        );
        // Fabric's profile carries sha1/size for most libraries but omits
        // them for fabric-loader and intermediary. Those two are the files
        // that matter most, so resolve their Maven `.sha1` sidecar instead
        // of treating "unknown" as a zero-byte manifest size.
        let checksum = match library.sha1.as_deref().and_then(neorf_valid_sha1) {
            Some(value) => value,
            None => neorf_library_sha1(http, config, source, &artifact_url, cancel)
                .await?
                .ok_or_else(|| {
                    NeoRFError::Invalid(format!("无法验证加载器文件 {} 的 SHA-1", library.name))
                })?,
        };

        let mut needed = !file_path.is_file();
        if !needed {
            let actual = hash::neorf_sha1_file(&file_path)
                .map_err(|source| super::neorf_io_error(&file_path, source))?;
            if !actual.eq_ignore_ascii_case(&checksum) {
                tokio::fs::remove_file(&file_path)
                    .await
                    .map_err(|source| super::neorf_io_error(&file_path, source))?;
                needed = true;
            }
        }
        if needed {
            let url = source.rewrite(&artifact_url);
            if let Some(size) = library.size {
                total_size = total_size.saturating_add(size);
            }
            queue.push(NeoRFDownloadItem {
                alternates: source.alternates(&artifact_url),
                url,
                path: file_path,
                sha1: Some(checksum),
                size: library.size,
                executable: false,
                label: "libraries".to_owned(),
            });
        }
        checked += 1;
        neorf_emit(events, neorf_resolve(checked, total));
    }

    if !queue.is_empty() {
        let events_for_progress = events.clone();
        let failures = config
            .downloads
            .clone()
            .download_all_lenient(
                queue,
                std::sync::Arc::new(move |progress| {
                    events_for_progress(NeoRFEvent::Progress {
                        downloaded: progress.downloaded,
                        total: total_size.max(progress.total),
                        element: "libraries".to_owned(),
                    });
                }),
            )
            .await?;
        for failure in &failures {
            neorf_emit(events, NeoRFEvent::Error(failure.to_string()));
        }
        if let Some(failure) = failures.into_iter().next() {
            // Prepare must fail when a loader jar fails, otherwise the
            // installation marker would describe an incomplete loader.
            return Err(failure.into());
        }
    }
    Ok(())
}

fn neorf_valid_sha1(value: &str) -> Option<String> {
    let value = value.trim();
    (value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| value.to_ascii_lowercase())
}

async fn neorf_library_sha1(
    http: &NeoRFHttpClient,
    config: &NeoRFInstallConfig,
    source: &NeoRFSourceMapper,
    artifact_url: &str,
    cancel: &NeoRFCancelToken,
) -> Result<Option<String>, NeoRFError> {
    let sidecar = format!("{artifact_url}.sha1");
    let mut candidates = vec![source.rewrite(&sidecar)];
    candidates.extend(source.alternates(&sidecar));
    let mut seen = Vec::new();
    for candidate in candidates {
        if seen.contains(&candidate) {
            continue;
        }
        seen.push(candidate.clone());
        let response = tokio::select! {
            biased;
            _ = cancel.cancelled() => return Err(NeoRFError::Cancelled),
            result = tokio::time::timeout(config.timeout, http.get(&candidate, None)) => result,
        };
        let Ok(Ok(response)) = response else {
            continue;
        };
        if !response.is_success() {
            continue;
        }
        if let Some(checksum) = response
            .body
            .split_whitespace()
            .next()
            .and_then(neorf_valid_sha1)
        {
            return Ok(Some(checksum));
        }
    }
    Ok(None)
}

fn neorf_resolve(done: usize, total: usize) -> NeoRFEvent {
    NeoRFEvent::Resolve { done, total }
}

#[allow(dead_code)]
fn neorf_library_file(loader_dir: &Path, name: &str) -> std::path::PathBuf {
    let info = neorf_library_path(name, None, None);
    loader_dir.join("libraries").join(info.path).join(info.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loader::NeoRFDownloadSource;
    use crate::network::NeoRFDownloader;
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn request(socket: &mut tokio::net::TcpStream) -> String {
        let mut bytes = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let n = socket.read(&mut buf).await.unwrap();
            bytes.extend_from_slice(&buf[..n]);
            if bytes.windows(4).any(|w| w == b"\r\n\r\n") {
                return String::from_utf8_lossy(&bytes).into_owned();
            }
            if n == 0 {
                return String::from_utf8_lossy(&bytes).into_owned();
            }
        }
    }

    struct NeoRFFixture {
        port: u16,
        dir: std::path::PathBuf,
        jar: Vec<u8>,
        server: tokio::task::JoinHandle<()>,
    }

    impl Drop for NeoRFFixture {
        fn drop(&mut self) {
            self.server.abort();
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    async fn fixture(label: &str, tamper: bool) -> NeoRFFixture {
        let dir = std::env::temp_dir().join(format!("neorf-fabric-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let jar = b"this is the actual Fabric loader jar".to_vec();
        let sha1 = hash::neorf_sha1_bytes(&jar);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let jar_server = jar.clone();
        let checksum = sha1.clone();
        let server = tokio::spawn(async move {
            let artifact_root = format!("http://127.0.0.1:{port}/");
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let request = request(&mut socket).await;
                let path = request
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("/");
                let (status, body): (&str, Vec<u8>) = if path.starts_with("/profile/") {
                    let profile = serde_json::json!({
                        "id": "fabric-loader-0.20.1-1.20.1",
                        "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
                        "arguments": {"game": [], "jvm": []},
                        "libraries": [
                            {"name": "net.fabricmc:fabric-loader:0.20.1", "url": artifact_root},
                            {"name": "org.test:hashed:1", "url": artifact_root, "sha1": checksum, "size": jar_server.len()}
                        ]
                    });
                    ("200 OK", serde_json::to_vec(&profile).unwrap())
                } else if path.starts_with("/mc/game/version_manifest_v2.json")
                    || path.starts_with("/v2/versions")
                {
                    let meta = serde_json::json!({
                        "game": [{"version": "1.20.1", "stable": true}],
                        "loader": [{"version": "0.20.1", "stable": true}]
                    });
                    ("200 OK", serde_json::to_vec(&meta).unwrap())
                } else if path.ends_with(".sha1") {
                    (
                        "200 OK",
                        format!("{sha1}  fabric-loader.jar\n").into_bytes(),
                    )
                } else if path.ends_with(".jar") {
                    let mut bytes = jar_server.clone();
                    if tamper && path.contains("fabric-loader") {
                        bytes[0] ^= 0xff;
                    }
                    ("200 OK", bytes)
                } else {
                    ("404 Not Found", Vec::new())
                };
                let header = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(header.as_bytes()).await;
                let _ = socket.write_all(&body).await;
            }
        });
        NeoRFFixture {
            port,
            dir,
            jar,
            server,
        }
    }

    fn config(f: &NeoRFFixture) -> NeoRFInstallConfig {
        NeoRFInstallConfig {
            kind: NeoRFLoaderKind::Fabric,
            minecraft_version: "1.20.1".to_owned(),
            build: "0.20.1".to_owned(),
            loader_dir: f.dir.join("loader"),
            java_path: f.dir.join("java.exe"),
            minecraft_jar: f.dir.join("client.jar"),
            minecraft_json: f.dir.join("1.20.1.json"),
            concurrency: 4,
            timeout: std::time::Duration::from_secs(3),
            source: NeoRFDownloadSource::Official,
            fallback_sources: false,
            downloads: NeoRFDownloader::new(NeoRFHttpClient::new().unwrap(), 4),
        }
    }

    fn local_endpoints(f: &NeoRFFixture) -> NeoRFEndpoints {
        let base = format!("http://127.0.0.1:{}", f.port);
        NeoRFEndpoints {
            metadata: Box::leak(format!("{base}/v2/versions").into_boxed_str()),
            profile: Box::leak(
                format!("{base}/profile/${{version}}/${{build}}/json").into_boxed_str(),
            ),
        }
    }

    #[test]
    fn valid_sha1_is_strict_and_normalized() {
        assert_eq!(
            neorf_valid_sha1("A".repeat(40).as_str()),
            Some("a".repeat(40))
        );
        assert_eq!(neorf_valid_sha1("not-a-hash"), None);
        assert_eq!(neorf_valid_sha1("g".repeat(40).as_str()), None);
    }

    #[tokio::test]
    async fn absent_profile_hashes_are_resolved_from_maven_sidecar_and_corrupt_cache_is_replaced() {
        let f = fixture("corrupt-cache", false).await;
        let config = config(&f);
        let loader_jar = config
            .loader_dir
            .join("libraries/net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar");
        std::fs::create_dir_all(loader_jar.parent().unwrap()).unwrap();
        std::fs::write(&loader_jar, b"old corrupt client copy").unwrap();
        let result = neorf_install_with_endpoints(
            &NeoRFHttpClient::new().unwrap(),
            &config,
            &(Arc::new(|_| {}) as NeoRFEventHandler),
            &NeoRFCancelToken::new(),
            local_endpoints(&f),
        )
        .await
        .unwrap();
        assert_eq!(result.json.libraries.len(), 2);
        assert_eq!(
            std::fs::read(&loader_jar).unwrap(),
            f.jar,
            "corrupt existing cache must be re-downloaded"
        );
        assert_eq!(
            hash::neorf_sha1_file(&loader_jar).unwrap(),
            hash::neorf_sha1_bytes(&f.jar)
        );
    }

    #[tokio::test]
    async fn loader_library_scan_is_reported_as_resolve_not_file_check() {
        let f = fixture("loader-resolve-events", false).await;
        let config = config(&f);
        let events: Arc<std::sync::Mutex<Vec<NeoRFEvent>>> =
            Arc::new(std::sync::Mutex::new(Vec::new()));
        let captured = events.clone();
        let result = neorf_install_with_endpoints(
            &NeoRFHttpClient::new().unwrap(),
            &config,
            &(Arc::new(move |event| captured.lock().unwrap().push(event)) as NeoRFEventHandler),
            &NeoRFCancelToken::new(),
            local_endpoints(&f),
        )
        .await
        .unwrap();
        assert_eq!(result.json.libraries.len(), 2);
        let events = events.lock().unwrap();
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, NeoRFEvent::Check { .. }))
        );
        let mut done = Vec::new();
        let mut total = None;
        for event in events.iter() {
            if let NeoRFEvent::Resolve {
                done: at,
                total: all,
            } = event
            {
                done.push(*at);
                total = Some(*all);
            }
        }
        assert!(!done.is_empty());
        assert!(done.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(done.last().copied(), total);
        assert!(done.contains(&total.unwrap()));
    }

    #[tokio::test]
    async fn mismatched_jar_hash_fails_installation_and_does_not_publish_file() {
        let f = fixture("hash-mismatch", true).await;
        let config = config(&f);
        let result = neorf_install_with_endpoints(
            &NeoRFHttpClient::new().unwrap(),
            &config,
            &(Arc::new(|_| {}) as NeoRFEventHandler),
            &NeoRFCancelToken::new(),
            local_endpoints(&f),
        )
        .await;
        assert!(
            result.is_err(),
            "bad hash must fail the loader installation"
        );
        let error = result.unwrap_err().to_string();
        assert!(
            error.contains("SHA-1 mismatch"),
            "the failure must come from checksum verification, got: {error}"
        );
        let loader_jar = config
            .loader_dir
            .join("libraries/net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar");
        assert!(
            !loader_jar.exists(),
            "mismatching bytes must never become a final library"
        );
        assert!(!config.loader_dir.join("libraries/net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar.neorf-part").exists());
    }

    #[test]
    fn loader_version_file_no_longer_copies_the_client_jar() {
        let root =
            std::env::temp_dir().join(format!("neorf-fabric-placeholder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let client = root.join("client.jar");
        std::fs::create_dir_all(client.parent().unwrap()).unwrap();
        std::fs::write(&client, b"the client jar").unwrap();
        let id = "fabric-loader-0.20.1-1.20.1";
        let loader = root.join("loader");
        neorf_write_version_files(&loader, id, &serde_json::json!({"id": id})).unwrap();
        let placeholder = loader.join("versions").join(id).join(format!("{id}.jar"));
        assert!(
            !placeholder.exists(),
            "new installs must not forge a loader version jar"
        );

        // An existing exact copy from an older launcher version is cleaned,
        // but an unrelated jar at that path is not removed.
        std::fs::create_dir_all(placeholder.parent().unwrap()).unwrap();
        std::fs::write(&placeholder, b"the client jar").unwrap();
        super::super::neorf_remove_client_placeholder(&loader, id, &client).unwrap();
        assert!(!placeholder.exists());
        std::fs::write(&placeholder, b"a real jar").unwrap();
        super::super::neorf_remove_client_placeholder(&loader, id, &client).unwrap();
        assert!(placeholder.exists());
        let _ = std::fs::remove_dir_all(root);
    }
}
