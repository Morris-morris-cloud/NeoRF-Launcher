use std::path::{Path, PathBuf};

use crate::foundation::cancel::NeoRFCancelToken;
use crate::foundation::events::{NeoRFEvent, NeoRFEventHandler};
use crate::foundation::hash;
use crate::foundation::maven::neorf_library_path;
use crate::foundation::options::NeoRFLoaderKind;
use crate::foundation::os::NeoRFPlatform;
use crate::foundation::rules;
use crate::network::{NeoRFDownloadItem, NeoRFHttpClient};
use crate::providers::forge::NeoRFForgeMeta;
use crate::providers::launchermeta::NeoRFLibrary;
use crate::providers::neoforge::{self, NeoRFNeoForgeMeta};

use super::patcher::NeoRFPatcher;
use super::source_mapper::NeoRFSourceMapper;
use super::{
    NeoRFError, NeoRFInstallConfig, NeoRFInstallSection, NeoRFInstalledLoader, NeoRFLoaderJson,
    archive, mirrors, neorf_emit, neorf_write_bytes, neorf_write_version_files,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeoRFFlavor {
    Forge,
    NeoForge,
}

#[derive(Debug, Clone)]
struct NeoRFInstaller {
    file_path: PathBuf,
    old_api: bool,
    version: String,
}

#[derive(Debug, Clone)]
struct NeoRFProfile {
    install: NeoRFInstallSection,
    version: serde_json::Value,
}

pub async fn neorf_install(
    http: &NeoRFHttpClient,
    config: &NeoRFInstallConfig,
    flavor: NeoRFFlavor,
    events: &NeoRFEventHandler,
    cancel: &NeoRFCancelToken,
) -> Result<NeoRFInstalledLoader, NeoRFError> {
    let installer = match flavor {
        NeoRFFlavor::Forge => neorf_download_forge_installer(http, config, events).await?,
        NeoRFFlavor::NeoForge => neorf_download_neoforge_installer(http, config, events).await?,
    };
    let profile = neorf_extract_profile(&installer.file_path, flavor)?;
    if flavor == NeoRFFlavor::NeoForge
        && profile.install.libraries.is_empty()
        && profile.install.processors.is_empty()
        && profile.install.path.is_none()
        && profile.install.file_path.is_none()
    {
        return Err(NeoRFError::Invalid("Invalid neoForge profile".into()));
    }

    let mut json = NeoRFLoaderJson::from_value(profile.version.clone(), config.loader_dir.clone())?;
    super::neorf_patch_libraries(&mut json, NeoRFPlatform::current());
    if let Some(id) = &json.id {
        neorf_write_version_files(&config.loader_dir, id, &profile.version)?;
        super::neorf_remove_client_placeholder(&config.loader_dir, id, &config.minecraft_jar)?;
    }

    let prefix = neorf_universal_prefix(flavor, installer.old_api);
    let skip_filter = neorf_extract_universal_jar(
        &profile.install,
        &installer.file_path,
        config,
        prefix,
        events,
    )?;
    neorf_download_libraries(http, config, &profile, &json, skip_filter, flavor, events).await?;
    neorf_patch(config, &profile.install, prefix, events, cancel).await?;
    Ok(NeoRFInstalledLoader {
        json,
        version: installer.version,
    })
}

fn neorf_universal_prefix(flavor: NeoRFFlavor, old_api: bool) -> &'static str {
    match flavor {
        NeoRFFlavor::Forge => "net.minecraftforge:forge",
        NeoRFFlavor::NeoForge if old_api => "net.neoforged:forge",
        NeoRFFlavor::NeoForge => "net.neoforged:neoforge",
    }
}

async fn neorf_download_forge_installer(
    http: &NeoRFHttpClient,
    config: &NeoRFInstallConfig,
    events: &NeoRFEventHandler,
) -> Result<NeoRFInstaller, NeoRFError> {
    let meta = NeoRFForgeMeta::new(http.clone());
    let metadata = meta.maven_metadata().await;
    let Some(builds) = metadata.get(&config.minecraft_version) else {
        return Err(NeoRFError::Unsupported(format!(
            "Forge {} not supported",
            config.minecraft_version
        )));
    };

    let build = match config.build.as_str() {
        "latest" => {
            let promotions = meta.promotions().await?;
            let key = format!("{}-latest", config.minecraft_version);
            promotions
                .promos
                .get(&key)
                .and_then(|promo| builds.iter().find(|b| b.contains(promo.as_str())))
                .cloned()
        }
        "recommended" => {
            let promotions = meta.promotions().await?;
            let promo = promotions
                .promos
                .get(&format!("{}-recommended", config.minecraft_version))
                .or_else(|| {
                    promotions
                        .promos
                        .get(&format!("{}-latest", config.minecraft_version))
                });
            promo
                .and_then(|promo| builds.iter().find(|b| b.contains(promo.as_str())))
                .cloned()
        }
        other => Some(other.to_owned()),
    };
    let chosen = build
        .as_ref()
        .and_then(|build| builds.iter().find(|b| *b == build))
        .cloned();
    let Some(chosen) = chosen else {
        return Err(NeoRFError::Unsupported(format!(
            "Build {} not found, Available builds: {}",
            build.unwrap_or_else(|| "undefined".to_owned()),
            builds.join(", ")
        )));
    };

    let build_meta = meta.build_meta(&chosen).await?;
    let candidates = [
        ("installer", NeoRFForgeMeta::installer_url(&chosen)),
        ("client", NeoRFForgeMeta::client_url(&chosen)),
        ("universal", NeoRFForgeMeta::universal_url(&chosen)),
    ];
    let mut selected = None;
    for (classifier, base_url) in candidates {
        if let Some(files) = build_meta.classifiers.get(classifier)
            && let Some((ext, md5)) = files.iter().next()
        {
            selected = Some((base_url, ext.clone(), md5.clone()));
            break;
        }
    }
    let Some((base_url, ext, expected_md5)) = selected else {
        return Err(NeoRFError::Invalid("Invalid forge installer".into()));
    };

    let url = format!("{base_url}.{ext}");
    let folder = config
        .loader_dir
        .join("libraries")
        .join("net")
        .join("minecraftforge")
        .join("installer");
    let file_name = url.rsplit('/').next().unwrap_or_default().to_owned();
    let installer_path = folder.join(&file_name);
    if !installer_path.exists() {
        neorf_download_single(config, &url, &installer_path, &file_name, events).await?;
    }
    let actual = hash::neorf_md5_file(&installer_path)
        .map_err(|source| super::neorf_io_error(&installer_path, source))?;
    if !actual.eq_ignore_ascii_case(&expected_md5) {
        let _ = std::fs::remove_file(&installer_path);
        return Err(NeoRFError::Invalid("Invalid hash".into()));
    }
    Ok(NeoRFInstaller {
        file_path: installer_path,
        old_api: true,
        version: chosen,
    })
}

async fn neorf_download_neoforge_installer(
    http: &NeoRFHttpClient,
    config: &NeoRFInstallConfig,
    events: &NeoRFEventHandler,
) -> Result<NeoRFInstaller, NeoRFError> {
    let meta = NeoRFNeoForgeMeta::new(http.clone());
    let legacy = meta.legacy_versions().await?;
    let modern = meta.versions().await?;
    let needle = format!("{}-", config.minecraft_version);
    let mut old_api = true;
    let mut versions: Vec<String> = legacy
        .versions
        .into_iter()
        .filter(|version| version.contains(&needle))
        .collect();
    if versions.is_empty() {
        versions = modern
            .versions
            .into_iter()
            .filter(|version| {
                neoforge::neorf_minecraft_version_of(version).as_deref()
                    == Some(config.minecraft_version.as_str())
            })
            .collect();
        old_api = false;
    }
    if versions.is_empty() {
        return Err(NeoRFError::Unsupported(format!(
            "NeoForge doesn't support Minecraft {}",
            config.minecraft_version
        )));
    }
    let build = match config.build.as_str() {
        "latest" | "recommended" => versions.last().cloned(),
        other => versions.iter().find(|v| *v == other).cloned(),
    };
    let Some(build) = build else {
        return Err(NeoRFError::Unsupported(format!(
            "NeoForge Loader {} not found, Available builds: {}",
            config.build,
            versions.join(", ")
        )));
    };
    let url = if old_api {
        NeoRFNeoForgeMeta::legacy_installer_url(&build)
    } else {
        NeoRFNeoForgeMeta::installer_url(&build)
    };
    let expected_sha1 = neorf_official_sha1(http, &url).await?;
    let folder = config
        .loader_dir
        .join("libraries")
        .join("net")
        .join("neoforged")
        .join("installer");
    let file_name = format!("neoForge-{build}-installer.jar");
    let installer_path = folder.join(&file_name);
    if !installer_path.exists() {
        neorf_download_single(config, &url, &installer_path, &file_name, events).await?;
    }
    let actual = hash::neorf_sha1_file(&installer_path)
        .map_err(|source| super::neorf_io_error(&installer_path, source))?;
    if !actual.eq_ignore_ascii_case(&expected_sha1) {
        let _ = std::fs::remove_file(&installer_path);
        return Err(NeoRFError::Invalid(
            "Invalid NeoForge installer hash".into(),
        ));
    }
    Ok(NeoRFInstaller {
        file_path: installer_path,
        old_api,
        version: build,
    })
}

async fn neorf_official_sha1(http: &NeoRFHttpClient, url: &str) -> Result<String, NeoRFError> {
    let sidecar = format!("{url}.sha1");
    let response = http.get(&sidecar, None).await?;
    if !response.is_success() {
        return Err(NeoRFError::Invalid(format!(
            "unable to verify NeoForge installer: {sidecar} returned {}",
            response.status
        )));
    }
    response
        .body
        .split_whitespace()
        .next()
        .filter(|value| value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .map(str::to_string)
        .ok_or_else(|| {
            NeoRFError::Invalid("NeoForge installer checksum sidecar is malformed".to_owned())
        })
}

async fn neorf_download_single(
    config: &NeoRFInstallConfig,
    url: &str,
    path: &Path,
    file_name: &str,
    events: &NeoRFEventHandler,
) -> Result<(), NeoRFError> {
    let events = events.clone();
    let label = file_name.to_owned();
    let url = NeoRFSourceMapper::new(config.source).rewrite(url);
    config
        .downloads
        .clone()
        .download_all(
            vec![NeoRFDownloadItem {
                url,
                path: path.to_path_buf(),
                sha1: None,
                size: None,
                executable: false,
                label: label.clone(),
                alternates: Vec::new(),
            }],
            std::sync::Arc::new(move |progress| {
                events(NeoRFEvent::Progress {
                    downloaded: progress.downloaded,
                    total: progress.total,
                    element: label.clone(),
                });
            }),
        )
        .await?;
    Ok(())
}

fn neorf_extract_profile(
    installer: &Path,
    flavor: NeoRFFlavor,
) -> Result<NeoRFProfile, NeoRFError> {
    let name = match flavor {
        NeoRFFlavor::Forge => "forge",
        NeoRFFlavor::NeoForge => "neoForge",
    };
    let Some(content) = archive::neorf_read_entry(installer, "install_profile.json")? else {
        return Err(NeoRFError::Invalid(format!("Invalid {name} installer")));
    };
    let origin: serde_json::Value = serde_json::from_slice(&content)?;
    if let Some(install) = origin.get("install") {
        let install: NeoRFInstallSection = serde_json::from_value(install.clone())?;
        let version = origin
            .get("versionInfo")
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        return Ok(NeoRFProfile { install, version });
    }
    let install: NeoRFInstallSection = serde_json::from_value(origin)?;
    let json_name = install
        .json
        .as_deref()
        .unwrap_or("/version.json")
        .rsplit('/')
        .next()
        .unwrap_or("version.json")
        .to_owned();
    let Some(extra) = archive::neorf_read_entry(installer, &json_name)? else {
        return Err(NeoRFError::Invalid(match flavor {
            NeoRFFlavor::Forge => "Invalid additional JSON in forge installer".to_owned(),
            NeoRFFlavor::NeoForge => {
                "Unable to read additional JSON from neoForge installer".to_owned()
            }
        }));
    };
    let version: serde_json::Value = serde_json::from_slice(&extra)?;
    Ok(NeoRFProfile { install, version })
}

fn neorf_extract_universal_jar(
    install: &NeoRFInstallSection,
    installer: &Path,
    config: &NeoRFInstallConfig,
    universal_prefix: &str,
    events: &NeoRFEventHandler,
) -> Result<bool, NeoRFError> {
    let libraries_dir = config.loader_dir.join("libraries");
    let mut skip_filter = true;

    if let Some(file_path) = &install.file_path {
        let info = neorf_library_path(install.path.as_deref().unwrap_or_default(), None, None);
        neorf_emit(
            events,
            NeoRFEvent::Extract(format!("Extracting {}...", info.name)),
        );
        if let Some(content) = archive::neorf_read_entry(installer, file_path)? {
            neorf_write_bytes(&libraries_dir.join(&info.path).join(&info.name), &content)?;
        }
    } else if let Some(path) = &install.path {
        let info = neorf_library_path(path, None, None);
        let entries =
            archive::neorf_list_entries_containing(installer, &format!("maven/{}", info.path))?;
        for entry in entries {
            let file_name = entry.rsplit('/').next().unwrap_or_default().to_owned();
            neorf_emit(
                events,
                NeoRFEvent::Extract(format!("Extracting {file_name}...")),
            );
            let Some(content) = archive::neorf_read_entry(installer, &entry)? else {
                continue;
            };
            neorf_write_bytes(&libraries_dir.join(&info.path).join(&file_name), &content)?;
        }
    } else {
        skip_filter = false;
    }

    if !install.processors.is_empty() {
        let universal = install
            .libraries
            .iter()
            .find(|library| library.name.starts_with(universal_prefix))
            .map(|library| library.name.as_str());
        if let Some(client_data) = archive::neorf_read_entry(installer, "data/client.lzma")? {
            let coordinate = install.path.as_deref().or(universal).unwrap_or_default();
            let info = neorf_library_path(coordinate, Some("-clientdata"), Some(".lzma"));
            neorf_write_bytes(
                &libraries_dir.join(&info.path).join(&info.name),
                &client_data,
            )?;
            neorf_emit(
                events,
                NeoRFEvent::Extract(format!("Extracting {}...", info.name)),
            );
        }
    }
    Ok(skip_filter)
}

async fn neorf_download_libraries(
    http: &NeoRFHttpClient,
    config: &NeoRFInstallConfig,
    profile: &NeoRFProfile,
    json: &NeoRFLoaderJson,
    skip_filter: bool,
    flavor: NeoRFFlavor,
    events: &NeoRFEventHandler,
) -> Result<(), NeoRFError> {
    let mut libraries: Vec<NeoRFLibrary> = json.libraries.clone();
    libraries.extend(profile.install.libraries.iter().cloned());
    let mut seen = std::collections::HashSet::new();
    libraries.retain(|library| seen.insert(library.name.clone()));

    let skip_prefixes: &[&str] = match flavor {
        NeoRFFlavor::Forge => &[
            "net.minecraftforge:forge:",
            "net.minecraftforge:minecraftforge:",
        ],
        NeoRFFlavor::NeoForge => &[
            "net.minecraftforge:neoforged:",
            "net.minecraftforge:minecraftforge:",
        ],
    };
    let platform = NeoRFPlatform::current();
    let total = libraries.len();
    let mut checked = 0usize;
    let mut queue = Vec::new();
    let mut total_size = 0u64;
    let libraries_dir = config.loader_dir.join("libraries");
    neorf_emit(events, neorf_resolve(checked, total));

    for library in &libraries {
        let artifact_url = library
            .downloads
            .as_ref()
            .and_then(|d| d.artifact.as_ref())
            .map(|a| a.url.as_str())
            .filter(|url| !url.is_empty());
        if skip_filter
            && skip_prefixes
                .iter()
                .any(|prefix| library.name.contains(prefix))
            && artifact_url.is_none()
        {
            checked += 1;
            neorf_emit(events, neorf_resolve(checked, total));
            continue;
        }

        let skip = match flavor {
            NeoRFFlavor::Forge => {
                rules::neorf_skip_library_node(library.rules.as_deref(), platform)
            }
            NeoRFFlavor::NeoForge => library.rules.is_some(),
        };
        if skip {
            checked += 1;
            neorf_emit(events, neorf_resolve(checked, total));
            continue;
        }

        let natives_suffix = match flavor {
            NeoRFFlavor::Forge => library
                .natives
                .as_ref()
                .and_then(|natives| natives.get(platform.mojang_name()))
                .cloned(),
            NeoRFFlavor::NeoForge => None,
        };
        let suffix = natives_suffix.as_ref().map(|s| format!("-{s}"));
        let info = neorf_library_path(&library.name, suffix.as_deref(), None);
        let file_path = libraries_dir.join(&info.path).join(&info.name);
        let sha1 = library
            .downloads
            .as_ref()
            .and_then(|d| d.artifact.as_ref())
            .map(|a| a.sha1.clone())
            .or_else(|| library.sha1.clone())
            .filter(|value| value.len() == 40 && value.bytes().all(|b| b.is_ascii_hexdigit()));
        let mut needs_download = !file_path.is_file();
        if !needs_download && let Some(expected) = sha1.as_deref() {
            let valid = hash::neorf_sha1_file(&file_path)
                .map(|actual| actual.eq_ignore_ascii_case(expected))
                .unwrap_or(false);
            if !valid {
                let _ = std::fs::remove_file(&file_path);
                needs_download = true;
            }
        }

        if needs_download {
            let base = if natives_suffix.is_some() {
                format!("{}/", info.path)
            } else {
                format!("{}/{}", info.path, info.name)
            };
            let mut url = None;
            let mut size = None;
            if let Some((mirror_url, mirror_size)) =
                mirrors::neorf_check_mirror(http, &base, config.timeout).await
            {
                url = Some(mirror_url);
                // A successful HEAD without Content-Length is not a zero-byte
                // file. Never pass it as an expected size to verification.
                size = (mirror_size > 0).then_some(mirror_size);
            } else if let Some(artifact) =
                library.downloads.as_ref().and_then(|d| d.artifact.as_ref())
            {
                url = Some(artifact.url.clone());
                size = Some(artifact.size);
            }
            let Some(url) = url.filter(|u| !u.is_empty()) else {
                return Err(NeoRFError::Invalid(format!(
                    "Impossible to download {}",
                    info.name
                )));
            };
            if let Some(size) = size {
                total_size += size;
            }
            queue.push(NeoRFDownloadItem {
                url: NeoRFSourceMapper::new(config.source).rewrite(&url),
                alternates: NeoRFSourceMapper::new(config.source)
                    .with_fallbacks(config.fallback_sources)
                    .alternates(&url),
                path: file_path,
                sha1: sha1.clone(),
                size,
                executable: false,
                label: "libraries".to_owned(),
            });
        }
        checked += 1;
        neorf_emit(events, neorf_resolve(checked, total));
    }

    if !queue.is_empty() {
        neorf_emit(events, NeoRFEvent::Prepare("download".to_owned()));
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
            // Returning Ok after a failed library would let the caller write
            // an installed marker for an incomplete loader.
            return Err(failure.into());
        }
    }
    neorf_emit(events, NeoRFEvent::Prepare("install-loader".to_owned()));
    Ok(())
}

async fn neorf_patch(
    config: &NeoRFInstallConfig,
    install: &NeoRFInstallSection,
    universal_prefix: &str,
    events: &NeoRFEventHandler,
    cancel: &NeoRFCancelToken,
) -> Result<(), NeoRFError> {
    if install.processors.is_empty() {
        return Ok(());
    }
    let patcher = NeoRFPatcher::new(config, universal_prefix);
    if !patcher.check(install) {
        patcher.patch(install, events, cancel).await?;
    }
    neorf_emit(events, NeoRFEvent::Prepare("launch".to_owned()));
    Ok(())
}

fn neorf_resolve(done: usize, total: usize) -> NeoRFEvent {
    NeoRFEvent::Resolve { done, total }
}

#[allow(dead_code)]
fn neorf_kind_name(kind: NeoRFLoaderKind) -> &'static str {
    kind.name()
}
