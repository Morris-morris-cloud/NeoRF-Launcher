mod lwjgl;
pub mod patches;

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::foundation::maven::NeoRFMavenCoordinate;
use crate::foundation::options::NeoRFLaunchOptions;
use crate::foundation::os::{self, NeoRFArch, NeoRFPlatform};
use crate::foundation::rules;
use crate::loader::source_mapper;
use crate::loader::source_mapper::{NeoRFDownloadSource, NeoRFSourceMapper};
use crate::network::{self, NeoRFDownloadItem, NeoRFHttpClient};
use crate::providers::launchermeta::{self, NeoRFLauncherMeta, NeoRFVersionJson};

pub const NEORF_LABEL_LIBRARIES: &str = "Libraries";
pub const NEORF_LABEL_NATIVE: &str = "Native";
pub const NEORF_LABEL_LOG_CONFIGS: &str = "Log_configs";
pub const NEORF_LABEL_ASSETS: &str = "Assets";
pub const NEORF_LABEL_JAVA: &str = "Java";

const NEORF_DEFAULT_JAVA_COMPONENT: &str = "jre-legacy";

#[derive(Debug, Clone)]
pub struct NeoRFResolver {
    meta: NeoRFLauncherMeta,
    http: NeoRFHttpClient,
    platform: NeoRFPlatform,
    arch: NeoRFArch,
    source: NeoRFSourceMapper,
}

#[derive(Debug, Clone)]
pub struct NeoRFResolvedVersion {
    pub id: String,
    pub json: NeoRFVersionJson,
    pub raw: String,
}

#[derive(Debug, Clone, Default)]
pub struct NeoRFGameFiles {
    pub downloads: Vec<NeoRFDownloadItem>,
    pub content: Vec<NeoRFContentFile>,
    pub natives: Vec<PathBuf>,
    pub java_executable: Option<PathBuf>,
    pub azul: Option<NeoRFAzulRequest>,
    pub asset_index_id: Option<String>,
    pub legacy_assets: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeoRFAzulRequest {
    pub major_version: String,
    pub package_type: String,
}

impl NeoRFAzulRequest {
    pub fn new(major_version: impl Into<String>, package_type: Option<String>) -> Self {
        Self {
            major_version: major_version.into(),
            package_type: package_type.unwrap_or_else(|| "jre".to_owned()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeoRFContentFile {
    pub path: PathBuf,
    pub content: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFCustomFile {
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub hash: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub url: String,
}

#[derive(Debug, thiserror::Error)]
pub enum NeoRFError {
    #[error(transparent)]
    Meta(#[from] launchermeta::NeoRFError),
    #[error(transparent)]
    Network(#[from] network::NeoRFError),
    #[error("Minecraft {0} is not found.")]
    VersionNotFound(String),
    #[error("no mojang java runtime for this platform")]
    UnsupportedPlatform,
    #[error("java runtime component {component} is not available for {platform}")]
    JavaRuntimeUnavailable { component: String, platform: String },
    #[error("java executable not found in runtime manifest for {0}")]
    JavaExecutableMissing(String),
    #[error("version json has no client download")]
    MissingClient,
    #[error("custom files url {url} answered status {status}")]
    CustomFiles { url: String, status: u16 },
    #[error("unsafe path in download metadata: {0}")]
    UnsafePath(String),
    #[error("metadata digest mismatch for {url}: {message}")]
    Integrity { url: String, message: String },
}

fn neorf_verify_metadata(
    raw: &str,
    expected_sha1: Option<&str>,
    expected_size: Option<u64>,
    url: &str,
) -> Result<(), NeoRFError> {
    if let Some(expected) = expected_sha1
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let actual = crate::foundation::hash::neorf_sha1_bytes(raw.as_bytes());
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(NeoRFError::Integrity {
                url: url.to_owned(),
                message: format!("SHA-1 mismatch: expected {expected}, got {actual}"),
            });
        }
    }
    if let Some(expected) = expected_size
        && expected > 0
        && raw.len() as u64 != expected
    {
        return Err(NeoRFError::Integrity {
            url: url.to_owned(),
            message: format!("size mismatch: expected {expected}, got {}", raw.len()),
        });
    }
    Ok(())
}

fn neorf_validate_game_paths(root: &Path, files: &NeoRFGameFiles) -> Result<(), NeoRFError> {
    let root_abs = std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf());
    let root_canonical = std::fs::canonicalize(&root_abs).ok();
    let paths = files
        .downloads
        .iter()
        .map(|item| item.path.as_path())
        .chain(files.content.iter().map(|content| content.path.as_path()));
    for path in paths {
        if path
            .components()
            .any(|part| matches!(part, std::path::Component::ParentDir))
        {
            return Err(NeoRFError::UnsafePath(path.display().to_string()));
        }
        let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        if !absolute.starts_with(&root_abs) {
            return Err(NeoRFError::UnsafePath(path.display().to_string()));
        }
        if let Ok(metadata) = std::fs::symlink_metadata(&absolute)
            && metadata.file_type().is_symlink()
        {
            return Err(NeoRFError::UnsafePath(path.display().to_string()));
        }
        if let Some(root_canonical) = &root_canonical {
            let mut ancestor = absolute.parent();
            while let Some(parent) = ancestor {
                if parent.exists() {
                    let canonical = std::fs::canonicalize(parent)
                        .map_err(|_| NeoRFError::UnsafePath(path.display().to_string()))?;
                    if !canonical.starts_with(root_canonical) {
                        return Err(NeoRFError::UnsafePath(path.display().to_string()));
                    }
                    break;
                }
                ancestor = parent.parent();
            }
        }
    }
    Ok(())
}

pub fn neorf_is_old(json: &NeoRFVersionJson) -> bool {
    matches!(json.assets.as_deref(), Some("legacy") | Some("pre-1.6"))
}

pub fn neorf_java_runtime_candidates(platform_key: &str) -> Vec<&str> {
    match platform_key {
        "mac-os-arm64" => vec![platform_key, "mac-os"],
        "windows-arm64" => vec![platform_key, "windows-x64"],
        other => vec![other],
    }
}

impl NeoRFResolver {
    pub fn new(http: NeoRFHttpClient) -> Self {
        Self {
            meta: NeoRFLauncherMeta::new(http.clone()),
            http,
            platform: NeoRFPlatform::current(),
            arch: NeoRFArch::current(),
            source: NeoRFSourceMapper::new(NeoRFDownloadSource::Official),
        }
    }

    pub fn with_target(mut self, platform: NeoRFPlatform, arch: NeoRFArch) -> Self {
        self.platform = platform;
        self.arch = arch;
        self
    }

    pub fn with_intel_mac(mut self, enabled: bool) -> Self {
        self.arch = os::neorf_effective_arch(self.platform, self.arch, enabled);
        self
    }

    pub fn with_source(mut self, source: NeoRFDownloadSource) -> Self {
        self.meta = self.meta.clone().with_source(source);
        self.source = NeoRFSourceMapper::new(source);
        self
    }

    pub fn source(&self) -> NeoRFDownloadSource {
        self.source.source()
    }

    pub fn platform(&self) -> NeoRFPlatform {
        self.platform
    }

    pub fn arch(&self) -> NeoRFArch {
        self.arch
    }

    pub fn meta(&self) -> &NeoRFLauncherMeta {
        &self.meta
    }

    pub async fn pin_source(&mut self) -> NeoRFDownloadSource {
        let resolved = source_mapper::neorf_resolve_source(&self.http, self.source.source()).await;
        if resolved != self.source.source() {
            self.source = NeoRFSourceMapper::new(resolved);
            self.meta = self.meta.clone().with_source(resolved);
        }
        resolved
    }

    pub async fn resolve_version(
        &mut self,
        requested: &str,
    ) -> Result<NeoRFResolvedVersion, NeoRFError> {
        let mut prefetched = None;
        if self.source.source() == NeoRFDownloadSource::Auto {
            let (resolved, manifest) = source_mapper::neorf_resolve_source_with_manifest(
                &self.http,
                NeoRFDownloadSource::Auto,
            )
            .await;
            if resolved != self.source.source() {
                self.source = NeoRFSourceMapper::automatic(resolved);
                self.meta = self.meta.clone().with_source(resolved);
            }
            prefetched = manifest.and_then(|raw| serde_json::from_str(&raw).ok());
        } else {
            self.pin_source().await;
        }
        let manifest = match prefetched {
            Some(manifest) => manifest,
            None => self.meta.version_manifest().await?,
        };
        let id = manifest.resolve_id(requested).to_owned();
        let entry = manifest
            .find(&id)
            .ok_or_else(|| NeoRFError::VersionNotFound(id.clone()))?;
        let (mut json, mut raw) = match self.meta.version_json(&entry.url).await {
            Ok((json, raw))
                if neorf_verify_metadata(&raw, entry.sha1.as_deref(), None, &entry.url).is_ok() =>
            {
                (json, raw)
            }
            _ => {
                let pair = self
                    .official_json(&neorf_official_metadata_url(&entry.url))
                    .await?;
                neorf_verify_metadata(&pair.1, entry.sha1.as_deref(), None, &entry.url)?;
                pair
            }
        };
        if self.platform == NeoRFPlatform::Linux
            && matches!(self.arch, NeoRFArch::Arm | NeoRFArch::Arm64)
            && let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&raw)
            && lwjgl::neorf_process(&mut value, self.arch)
            && let Ok(patched) = serde_json::from_value::<NeoRFVersionJson>(value.clone())
            && let Ok(text) = serde_json::to_string(&value)
        {
            json = patched;
            raw = text;
        }
        json.libraries = patches::neorf_apply(&json.libraries, self.platform);
        Ok(NeoRFResolvedVersion { id, json, raw })
    }

    pub async fn resolve_files(
        &self,
        version: &NeoRFResolvedVersion,
        options: &NeoRFLaunchOptions,
    ) -> Result<NeoRFGameFiles, NeoRFError> {
        let root = options.root.as_path();
        let mut files = NeoRFGameFiles::default();
        self.resolve_libraries(&version.json, root, &mut files);
        self.resolve_client(version, root, &mut files)?;
        self.resolve_logging(&version.json, root, &mut files);
        if let Some(url) = &options.url {
            self.resolve_custom_files(url, options.instance.as_deref(), root, &mut files)
                .await?;
        }
        self.resolve_assets(&version.json, root, &mut files).await?;
        if options.java.path.is_none() {
            match &options.java.version {
                Some(forced) => {
                    files.azul = Some(NeoRFAzulRequest::new(
                        forced.clone(),
                        options.java.kind.clone(),
                    ));
                }
                None => match self.resolve_java(&version.json, root, &mut files).await {
                    Ok(()) => {}
                    Err(
                        NeoRFError::UnsupportedPlatform
                        | NeoRFError::JavaRuntimeUnavailable { .. }
                        | NeoRFError::JavaExecutableMissing(_),
                    ) => {
                        files.java_executable = None;
                        files
                            .downloads
                            .retain(|item| item.label != NEORF_LABEL_JAVA);
                        let major = version
                            .json
                            .java_version
                            .as_ref()
                            .map(|j| j.major_version.to_string())
                            .unwrap_or_else(|| "8".to_owned());
                        files.azul = Some(NeoRFAzulRequest::new(major, options.java.kind.clone()));
                    }
                    Err(error) => return Err(error),
                },
            }
        }
        neorf_validate_game_paths(root, &files)?;
        Ok(files)
    }

    pub fn resolve_libraries(
        &self,
        json: &NeoRFVersionJson,
        root: &Path,
        files: &mut NeoRFGameFiles,
    ) {
        let libraries_dir = root.join("libraries");
        let context = rules::NeoRFRuleContext::new(self.platform, self.arch);
        for library in &json.libraries {
            let downloads = library.downloads.as_ref();
            if let Some(rules) = &library.rules
                && !rules::neorf_allowed(rules, &context)
            {
                continue;
            }
            let (artifact, label) = if let Some(natives) = &library.natives {
                let Some(native) =
                    crate::foundation::os::neorf_native_classifier(natives, self.platform)
                else {
                    continue;
                };
                let classifier = native.replace("${arch}", self.arch.bits());
                let artifact = downloads
                    .and_then(|d| d.classifiers.as_ref())
                    .and_then(|c| c.get(&classifier));
                (artifact, NEORF_LABEL_NATIVE)
            } else {
                (
                    downloads.and_then(|d| d.artifact.as_ref()),
                    NEORF_LABEL_LIBRARIES,
                )
            };
            let Some(artifact) = artifact else {
                continue;
            };
            let relative = match &artifact.path {
                Some(path) => path.clone(),
                None => match library.name.parse::<NeoRFMavenCoordinate>() {
                    Ok(coordinate) => coordinate.path(),
                    Err(_) => continue,
                },
            };
            let path = libraries_dir.join(relative);
            if label == NEORF_LABEL_NATIVE {
                files.natives.push(path.clone());
            }
            files.downloads.push(NeoRFDownloadItem {
                url: self.source.rewrite(&artifact.url),
                alternates: self.source.alternates(&artifact.url),
                path,
                sha1: Some(artifact.sha1.clone()),
                size: Some(artifact.size),
                executable: false,
                label: label.to_owned(),
            });
        }
    }

    fn resolve_client(
        &self,
        version: &NeoRFResolvedVersion,
        root: &Path,
        files: &mut NeoRFGameFiles,
    ) -> Result<(), NeoRFError> {
        let client = version
            .json
            .downloads
            .get("client")
            .ok_or(NeoRFError::MissingClient)?;
        let version_dir = root.join("versions").join(&version.id);
        files.downloads.push(NeoRFDownloadItem {
            url: self.source.rewrite(&client.url),
            alternates: self.source.alternates(&client.url),
            path: version_dir.join(format!("{}.jar", version.id)),
            sha1: Some(client.sha1.clone()),
            size: Some(client.size),
            executable: false,
            label: NEORF_LABEL_LIBRARIES.to_owned(),
        });
        files.content.push(NeoRFContentFile {
            path: version_dir.join(format!("{}.json", version.id)),
            content: version.raw.clone(),
        });
        Ok(())
    }

    fn resolve_logging(&self, json: &NeoRFVersionJson, root: &Path, files: &mut NeoRFGameFiles) {
        let Some(client) = json.logging.as_ref().and_then(|l| l.client.as_ref()) else {
            return;
        };
        files.downloads.push(NeoRFDownloadItem {
            url: self.source.rewrite(&client.file.url),
            alternates: self.source.alternates(&client.file.url),
            path: root
                .join("assets")
                .join("log_configs")
                .join(&client.file.id),
            sha1: Some(client.file.sha1.clone()),
            size: Some(client.file.size),
            executable: false,
            label: NEORF_LABEL_LOG_CONFIGS.to_owned(),
        });
    }

    async fn resolve_custom_files(
        &self,
        url: &str,
        instance: Option<&str>,
        root: &Path,
        files: &mut NeoRFGameFiles,
    ) -> Result<(), NeoRFError> {
        let response = self.http.get(url, None).await?;
        if !response.is_success() {
            return Err(NeoRFError::CustomFiles {
                url: url.to_owned(),
                status: response.status,
            });
        }
        let items: Vec<NeoRFCustomFile> = response.json()?;
        for item in items {
            if item.path.is_empty() {
                continue;
            }
            let label = item.path.split('/').next().unwrap_or_default().to_owned();
            let relative = match instance {
                Some(instance) => format!("instances/{instance}/{}", item.path),
                None => item.path.clone(),
            };
            files.downloads.push(NeoRFDownloadItem {
                url: self.source.rewrite(&item.url),
                alternates: self.source.alternates(&item.url),
                path: root.join(relative),
                sha1: item.hash,
                size: item.size,
                executable: false,
                label,
            });
        }
        Ok(())
    }

    async fn resolve_assets(
        &self,
        json: &NeoRFVersionJson,
        root: &Path,
        files: &mut NeoRFGameFiles,
    ) -> Result<(), NeoRFError> {
        let Some(index_ref) = &json.asset_index else {
            return Ok(());
        };
        let (index, raw) = match self.meta.asset_index(&index_ref.url).await {
            Ok((index, raw))
                if neorf_verify_metadata(
                    &raw,
                    Some(&index_ref.sha1),
                    Some(index_ref.size),
                    &index_ref.url,
                )
                .is_ok() =>
            {
                (index, raw)
            }
            _ => {
                let pair = self
                    .official_json(&neorf_official_metadata_url(&index_ref.url))
                    .await?;
                neorf_verify_metadata(
                    &pair.1,
                    Some(&index_ref.sha1),
                    Some(index_ref.size),
                    &index_ref.url,
                )?;
                pair
            }
        };
        let assets_dir = root.join("assets");
        files.content.push(NeoRFContentFile {
            path: assets_dir
                .join("indexes")
                .join(format!("{}.json", index_ref.id)),
            content: raw,
        });
        files.asset_index_id = Some(index_ref.id.clone());
        files.legacy_assets = neorf_is_old(json);
        let objects_dir = assets_dir.join("objects");
        for object in index.objects.values() {
            if object.hash.len() < 2 || !object.hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Err(NeoRFError::Integrity {
                    url: index_ref.url.clone(),
                    message: format!("invalid asset hash: {}", object.hash),
                });
            }
            files.downloads.push(NeoRFDownloadItem {
                url: self.source.rewrite(&object.url()),
                alternates: self.source.alternates(&object.url()),
                path: objects_dir.join(&object.hash[..2]).join(&object.hash),
                sha1: Some(object.hash.clone()),
                size: Some(object.size),
                executable: false,
                label: NEORF_LABEL_ASSETS.to_owned(),
            });
        }
        Ok(())
    }

    async fn resolve_java(
        &self,
        json: &NeoRFVersionJson,
        root: &Path,
        files: &mut NeoRFGameFiles,
    ) -> Result<(), NeoRFError> {
        let component = json
            .java_version
            .as_ref()
            .map(|j| j.component.clone())
            .unwrap_or_else(|| NEORF_DEFAULT_JAVA_COMPONENT.to_owned());
        let platform_key = os::neorf_java_runtime_platform(self.platform, self.arch)
            .ok_or(NeoRFError::UnsupportedPlatform)?;
        let index = self.meta.java_runtime_index().await?;
        let entry = neorf_java_runtime_candidates(platform_key)
            .into_iter()
            .find_map(|key| index.get(key)?.get(&component)?.first())
            .ok_or_else(|| NeoRFError::JavaRuntimeUnavailable {
                component: component.clone(),
                platform: platform_key.to_owned(),
            })?;
        let (manifest, _raw) = match self
            .meta
            .java_runtime_manifest_raw(&entry.manifest.url)
            .await
        {
            Ok((manifest, raw))
                if neorf_verify_metadata(
                    &raw,
                    Some(&entry.manifest.sha1),
                    Some(entry.manifest.size),
                    &entry.manifest.url,
                )
                .is_ok() =>
            {
                (manifest, raw)
            }
            _ => {
                let pair = self
                    .official_json::<crate::providers::launchermeta::NeoRFJavaRuntimeManifest>(
                        &neorf_official_metadata_url(&entry.manifest.url),
                    )
                    .await?;
                neorf_verify_metadata(
                    &pair.1,
                    Some(&entry.manifest.sha1),
                    Some(entry.manifest.size),
                    &entry.manifest.url,
                )?;
                pair
            }
        };

        let executable_suffix = self.platform.java_executable();
        let executable_key = manifest
            .files
            .keys()
            .filter(|key| key.ends_with(executable_suffix))
            .min_by_key(|key| key.len())
            .ok_or_else(|| NeoRFError::JavaExecutableMissing(component.clone()))?
            .clone();
        let prefix = executable_key
            .strip_suffix(executable_suffix)
            .unwrap_or_default()
            .to_owned();

        let runtime_dir = root.join("runtime").join(&component);
        for (relative, file) in &manifest.files {
            if file.kind != "file" {
                continue;
            }
            let Some(downloads) = &file.downloads else {
                continue;
            };
            let relative = relative.strip_prefix(prefix.as_str()).unwrap_or(relative);
            files.downloads.push(NeoRFDownloadItem {
                url: self.source.rewrite(&downloads.raw.url),
                alternates: self.source.alternates(&downloads.raw.url),
                path: runtime_dir.join(relative),
                sha1: Some(downloads.raw.sha1.clone()),
                size: Some(downloads.raw.size),
                executable: file.executable,
                label: NEORF_LABEL_JAVA.to_owned(),
            });
        }
        files.java_executable = Some(runtime_dir.join(executable_suffix));
        Ok(())
    }

    async fn official_json<T: serde::de::DeserializeOwned>(
        &self,
        url: &str,
    ) -> Result<(T, String), NeoRFError> {
        let response = self.http.get(url, None).await?;
        if !response.is_success() {
            return Err(NeoRFError::Integrity {
                url: url.to_owned(),
                message: format!("official metadata returned status {}", response.status),
            });
        }
        let parsed = serde_json::from_str(&response.body)
            .map_err(|error| NeoRFError::Network(network::NeoRFError::Decode(error)))?;
        Ok((parsed, response.body))
    }
}

fn neorf_official_metadata_url(url: &str) -> String {
    for mirror in [
        source_mapper::NEORF_BMCLAPI_ROOT,
        source_mapper::NEORF_HKMIRROR_ROOT,
    ] {
        if let Some(rest) = url.strip_prefix(mirror)
            && rest.starts_with("/v1/packages/")
        {
            return format!("{}{rest}", source_mapper::NEORF_OFFICIAL_PISTON_META);
        }
    }
    url.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::launchermeta::NeoRFVersionJson;

    fn resolver(platform: NeoRFPlatform, arch: NeoRFArch) -> NeoRFResolver {
        NeoRFResolver::new(NeoRFHttpClient::new().unwrap()).with_target(platform, arch)
    }

    fn version(json: &str) -> NeoRFVersionJson {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn filters_libraries_like_the_official_launcher() {
        let json = version(
            r#"{
            "id": "1.21.1", "mainClass": "m",
            "downloads": {"client": {"sha1": "c", "size": 1, "url": "cu"}},
            "libraries": [
                {"name": "org.lwjgl:lwjgl:3.3.3", "downloads": {"artifact": {"path": "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar", "sha1": "l", "size": 4, "url": "lu"}}},
                {"name": "org.lwjgl:lwjgl:3.3.3:natives-macos-arm64", "downloads": {"artifact": {"path": "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-macos-arm64.jar", "sha1": "n", "size": 5, "url": "nu"}}, "rules": [{"action": "allow", "os": {"name": "osx"}}]},
                {"name": "org.lwjgl:lwjgl:3.3.3:natives-windows", "downloads": {"artifact": {"path": "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar", "sha1": "w", "size": 5, "url": "wu"}}, "rules": [{"action": "allow", "os": {"name": "windows"}}]},
                {"name": "com.mojang:x:1", "downloads": {"artifact": {"path": "com/mojang/x/1/x-1.jar", "sha1": "x", "size": 1, "url": "xu"}}, "rules": [{"action": "allow"}, {"action": "disallow", "os": {"name": "osx"}}]}
            ]}"#,
        );
        let mut files = NeoRFGameFiles::default();
        resolver(NeoRFPlatform::MacOs, NeoRFArch::Arm64).resolve_libraries(
            &json,
            Path::new("/root"),
            &mut files,
        );
        let names: Vec<String> = files
            .downloads
            .iter()
            .map(|d| d.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            vec!["lwjgl-3.3.3.jar", "lwjgl-3.3.3-natives-macos-arm64.jar"]
        );
        assert!(files.natives.is_empty());

        let mut linux = NeoRFGameFiles::default();
        resolver(NeoRFPlatform::Linux, NeoRFArch::X64).resolve_libraries(
            &json,
            Path::new("/root"),
            &mut linux,
        );
        let linux_names: Vec<String> = linux
            .downloads
            .iter()
            .map(|d| d.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(linux_names, vec!["lwjgl-3.3.3.jar", "x-1.jar"]);
    }

    #[test]
    fn resolves_legacy_natives_classifiers() {
        let json = version(
            r#"{
            "id": "1.12.2", "mainClass": "m",
            "downloads": {"client": {"sha1": "c", "size": 1, "url": "cu"}},
            "libraries": [
                {"name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.4",
                 "natives": {"linux": "natives-linux", "windows": "natives-windows-${arch}", "osx": "natives-osx"},
                 "downloads": {"classifiers": {
                    "natives-osx": {"path": "org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-osx.jar", "sha1": "s", "size": 1, "url": "u"},
                    "natives-windows-64": {"path": "org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-windows-64.jar", "sha1": "s", "size": 1, "url": "u"}
                 }}}
            ]}"#,
        );
        let mut mac = NeoRFGameFiles::default();
        resolver(NeoRFPlatform::MacOs, NeoRFArch::X64).resolve_libraries(
            &json,
            Path::new("/root"),
            &mut mac,
        );
        assert_eq!(mac.natives.len(), 1);
        assert!(mac.natives[0].ends_with("lwjgl-platform-2.9.4-natives-osx.jar"));
        assert_eq!(mac.downloads[0].label, NEORF_LABEL_NATIVE);

        let mut win = NeoRFGameFiles::default();
        resolver(NeoRFPlatform::Windows, NeoRFArch::X64).resolve_libraries(
            &json,
            Path::new("/root"),
            &mut win,
        );
        assert!(win.natives[0].ends_with("lwjgl-platform-2.9.4-natives-windows-64.jar"));
    }

    #[test]
    fn accepts_node_platform_native_keys() {
        let json = version(
            r#"{
            "id": "1.12.2", "mainClass": "m",
            "downloads": {"client": {"sha1": "c", "size": 1, "url": "cu"}},
            "libraries": [
                {"name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.4",
                 "natives": {"darwin": "natives-osx", "win32": "natives-windows-${arch}"},
                 "downloads": {"classifiers": {
                    "natives-osx": {"path": "org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-osx.jar", "sha1": "s", "size": 1, "url": "u"},
                    "natives-windows-64": {"path": "org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-windows-64.jar", "sha1": "s", "size": 1, "url": "u"}
                 }}}
            ]}"#,
        );
        let mut mac = NeoRFGameFiles::default();
        resolver(NeoRFPlatform::MacOs, NeoRFArch::X64).resolve_libraries(
            &json,
            Path::new("/root"),
            &mut mac,
        );
        assert!(mac.natives[0].ends_with("lwjgl-platform-2.9.4-natives-osx.jar"));

        let mut win = NeoRFGameFiles::default();
        resolver(NeoRFPlatform::Windows, NeoRFArch::X64).resolve_libraries(
            &json,
            Path::new("/root"),
            &mut win,
        );
        assert!(win.natives[0].ends_with("lwjgl-platform-2.9.4-natives-windows-64.jar"));

        let mut linux = NeoRFGameFiles::default();
        resolver(NeoRFPlatform::Linux, NeoRFArch::X64).resolve_libraries(
            &json,
            Path::new("/root"),
            &mut linux,
        );
        assert!(linux.downloads.is_empty());
    }

    #[test]
    fn arm64_runtimes_fall_back_to_x64_like_the_official_launcher() {
        assert_eq!(
            neorf_java_runtime_candidates("mac-os-arm64"),
            vec!["mac-os-arm64", "mac-os"]
        );
        assert_eq!(
            neorf_java_runtime_candidates("windows-arm64"),
            vec!["windows-arm64", "windows-x64"]
        );
        assert_eq!(neorf_java_runtime_candidates("linux"), vec!["linux"]);
    }

    #[test]
    fn library_rules_follow_mojang_semantics() {
        let json = version(
            r#"{
            "id": "1.17.1", "mainClass": "m",
            "downloads": {"client": {"sha1": "c", "size": 1, "url": "cu"}},
            "libraries": [
                {"name": "org.lwjgl:lwjgl:3.2.1", "downloads": {"artifact": {"path": "org/lwjgl/lwjgl/3.2.1/lwjgl-3.2.1.jar", "sha1": "a", "size": 1, "url": "u"}}, "rules": [{"action": "allow", "os": {"name": "osx"}}]},
                {"name": "org.lwjgl:lwjgl:3.2.2", "downloads": {"artifact": {"path": "org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2.jar", "sha1": "b", "size": 1, "url": "u"}}, "rules": [{"action": "allow"}, {"action": "disallow", "os": {"name": "osx"}}]}
            ]}"#,
        );
        let mut mac = NeoRFGameFiles::default();
        resolver(NeoRFPlatform::MacOs, NeoRFArch::X64).resolve_libraries(
            &json,
            Path::new("/root"),
            &mut mac,
        );
        let mac_names: Vec<String> = mac
            .downloads
            .iter()
            .map(|d| d.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(mac_names, vec!["lwjgl-3.2.1.jar"]);

        let mut linux = NeoRFGameFiles::default();
        resolver(NeoRFPlatform::Linux, NeoRFArch::X64).resolve_libraries(
            &json,
            Path::new("/root"),
            &mut linux,
        );
        let linux_names: Vec<String> = linux
            .downloads
            .iter()
            .map(|d| d.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(linux_names, vec!["lwjgl-3.2.2.jar"]);
    }

    #[test]
    fn detects_old_versions() {
        let legacy =
            version(r#"{"id": "1.5.2", "assets": "legacy", "downloads": {}, "libraries": []}"#);
        assert!(neorf_is_old(&legacy));
        let modern = version(r#"{"id": "1.21", "assets": "17", "downloads": {}, "libraries": []}"#);
        assert!(!neorf_is_old(&modern));
    }

    #[test]
    fn metadata_digest_mismatch_is_rejected() {
        let raw = r#"{"id":"1.21.1"}"#;
        let good = crate::foundation::hash::neorf_sha1_bytes(raw.as_bytes());
        assert!(neorf_verify_metadata(raw, Some(&good), Some(raw.len() as u64), "test").is_ok());
        assert!(matches!(
            neorf_verify_metadata(raw, Some(&"0".repeat(40)), None, "test"),
            Err(NeoRFError::Integrity { .. })
        ));
        assert!(matches!(
            neorf_verify_metadata(raw, Some(&good), Some(raw.len() as u64 + 1), "test"),
            Err(NeoRFError::Integrity { .. })
        ));
    }

    #[test]
    fn download_plan_paths_cannot_escape_the_game_root() {
        let root = std::env::temp_dir().join(format!("neorf-path-plan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let make = |path: PathBuf| NeoRFGameFiles {
            downloads: vec![NeoRFDownloadItem {
                url: "https://example.invalid/file".into(),
                path,
                sha1: Some("a".repeat(40)),
                size: Some(1),
                executable: false,
                label: "test".into(),
                alternates: Vec::new(),
            }],
            ..NeoRFGameFiles::default()
        };
        assert!(neorf_validate_game_paths(&root, &make(root.join("libraries/a.jar"))).is_ok());
        assert!(matches!(
            neorf_validate_game_paths(&root, &make(root.join("../outside.jar"))),
            Err(NeoRFError::UnsafePath(_))
        ));
        assert!(matches!(
            neorf_validate_game_paths(&root, &make(root.parent().unwrap().join("outside.jar"))),
            Err(NeoRFError::UnsafePath(_))
        ));
        let _ = std::fs::remove_dir_all(root);
    }
}
