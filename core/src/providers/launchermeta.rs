use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::foundation::rules::NeoRFRule;
use crate::loader::source_mapper::{NeoRFDownloadSource, NeoRFSourceMapper};
use crate::network::{self, NeoRFHttpClient, NeoRFResponse};

pub const NEORF_VERSION_MANIFEST_URL: &str =
    "https://launchermeta.mojang.com/mc/game/version_manifest_v2.json";
pub const NEORF_JAVA_RUNTIME_INDEX_URL: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";
pub const NEORF_ASSETS_BASE_URL: &str = "https://resources.download.minecraft.net";

#[derive(Debug, Clone)]
pub struct NeoRFLauncherMeta {
    http: NeoRFHttpClient,
    source: NeoRFSourceMapper,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFVersionManifest {
    pub latest: NeoRFLatestVersions,
    pub versions: Vec<NeoRFVersionEntry>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFLatestVersions {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFVersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(rename = "releaseTime", default)]
    pub release_time: String,
}

impl NeoRFVersionManifest {
    pub fn resolve_id<'a>(&'a self, requested: &'a str) -> &'a str {
        match requested {
            "latest_release" | "release" | "latest" => &self.latest.release,
            "latest_snapshot" | "snapshot" => &self.latest.snapshot,
            other => other,
        }
    }

    pub fn find(&self, id: &str) -> Option<&NeoRFVersionEntry> {
        self.versions.iter().find(|v| v.id == id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NeoRFVersionJson {
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub main_class: String,
    #[serde(default)]
    pub inherits_from: Option<String>,
    #[serde(default)]
    pub arguments: Option<NeoRFArguments>,
    #[serde(default)]
    pub minecraft_arguments: Option<String>,
    #[serde(default)]
    pub asset_index: Option<NeoRFAssetIndexRef>,
    #[serde(default)]
    pub assets: Option<String>,
    #[serde(default)]
    pub downloads: HashMap<String, NeoRFArtifact>,
    #[serde(default)]
    pub libraries: Vec<NeoRFLibrary>,
    #[serde(default)]
    pub java_version: Option<NeoRFJavaVersion>,
    #[serde(default)]
    pub logging: Option<NeoRFLogging>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NeoRFArguments {
    #[serde(default)]
    pub game: Vec<NeoRFArgument>,
    #[serde(default)]
    pub jvm: Vec<NeoRFArgument>,
    #[serde(rename = "default-user-jvm", default)]
    pub default_user_jvm: Vec<NeoRFDefaultUserJvm>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFDefaultUserJvm {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<Vec<NeoRFRule>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<NeoRFArgumentValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum NeoRFArgument {
    Plain(String),
    Conditional {
        #[serde(default)]
        rules: Vec<NeoRFRule>,
        value: NeoRFArgumentValue,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum NeoRFArgumentValue {
    One(String),
    Many(Vec<String>),
}

impl NeoRFArgumentValue {
    pub fn values(&self) -> Vec<String> {
        match self {
            Self::One(value) => vec![value.clone()],
            Self::Many(values) => values.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NeoRFAssetIndexRef {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
    #[serde(default)]
    pub total_size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFArtifact {
    #[serde(default)]
    pub path: Option<String>,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFLibrary {
    pub name: String,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha1: Option<String>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(default)]
    pub downloads: Option<NeoRFLibraryDownloads>,
    #[serde(default)]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default)]
    pub rules: Option<Vec<NeoRFRule>>,
    #[serde(default)]
    pub extract: Option<NeoRFExtract>,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFLibraryDownloads {
    #[serde(default)]
    pub artifact: Option<NeoRFArtifact>,
    #[serde(default)]
    pub classifiers: Option<HashMap<String, NeoRFArtifact>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NeoRFExtract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NeoRFJavaVersion {
    pub component: String,
    pub major_version: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFLogging {
    #[serde(default)]
    pub client: Option<NeoRFLoggingClient>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFLoggingClient {
    pub argument: String,
    pub file: NeoRFLoggingFile,
    #[serde(rename = "type", default)]
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFLoggingFile {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFAssetIndex {
    #[serde(default)]
    pub objects: HashMap<String, NeoRFAssetObject>,
    #[serde(rename = "virtual", default)]
    pub is_virtual: bool,
    #[serde(default)]
    pub map_to_resources: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFAssetObject {
    pub hash: String,
    pub size: u64,
}

impl NeoRFAssetObject {
    pub fn relative_path(&self) -> String {
        format!("{}/{}", &self.hash[..2], self.hash)
    }

    pub fn url(&self) -> String {
        format!("{NEORF_ASSETS_BASE_URL}/{}", self.relative_path())
    }
}

pub type NeoRFJavaRuntimeIndex = HashMap<String, HashMap<String, Vec<NeoRFJavaRuntimeEntry>>>;

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFJavaRuntimeEntry {
    pub manifest: NeoRFJavaRuntimeManifestRef,
    pub version: NeoRFJavaRuntimeVersion,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFJavaRuntimeManifestRef {
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFJavaRuntimeVersion {
    pub name: String,
    #[serde(default)]
    pub released: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFJavaRuntimeManifest {
    pub files: HashMap<String, NeoRFJavaRuntimeFile>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFJavaRuntimeFile {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub executable: bool,
    #[serde(default)]
    pub downloads: Option<NeoRFJavaRuntimeDownloads>,
    #[serde(default)]
    pub target: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFJavaRuntimeDownloads {
    pub raw: NeoRFArtifact,
    #[serde(default)]
    pub lzma: Option<NeoRFArtifact>,
}

#[derive(Debug, thiserror::Error)]
pub enum NeoRFError {
    #[error(transparent)]
    Network(#[from] network::NeoRFError),
    #[error("unexpected response from {url} (status {status})")]
    Unexpected { url: String, status: u16 },
}

impl NeoRFLauncherMeta {
    pub fn new(http: NeoRFHttpClient) -> Self {
        Self {
            http,
            source: NeoRFSourceMapper::new(NeoRFDownloadSource::Official),
        }
    }

    pub fn with_source(mut self, source: NeoRFDownloadSource) -> Self {
        self.source = NeoRFSourceMapper::new(source);
        self
    }

    pub fn source(&self) -> NeoRFDownloadSource {
        self.source.source()
    }

    pub fn source_mapper(&self) -> NeoRFSourceMapper {
        self.source
    }

    pub async fn version_manifest(&self) -> Result<NeoRFVersionManifest, NeoRFError> {
        self.get_json(&self.source.version_manifest_url())
            .await
            .map(|(v, _)| v)
    }

    pub async fn version_json(&self, url: &str) -> Result<(NeoRFVersionJson, String), NeoRFError> {
        self.get_json(url).await
    }

    pub async fn asset_index(&self, url: &str) -> Result<(NeoRFAssetIndex, String), NeoRFError> {
        self.get_json(url).await
    }

    pub async fn java_runtime_index(&self) -> Result<NeoRFJavaRuntimeIndex, NeoRFError> {
        self.get_json(&self.source.java_runtime_index_url())
            .await
            .map(|(v, _)| v)
    }

    pub async fn java_runtime_manifest(
        &self,
        url: &str,
    ) -> Result<NeoRFJavaRuntimeManifest, NeoRFError> {
        self.get_json(url).await.map(|(v, _)| v)
    }

    pub async fn java_runtime_manifest_raw(
        &self,
        url: &str,
    ) -> Result<(NeoRFJavaRuntimeManifest, String), NeoRFError> {
        self.get_json(url).await
    }

    async fn get_json<T: serde::de::DeserializeOwned>(
        &self,
        url: &str,
    ) -> Result<(T, String), NeoRFError> {
        let target = self.source.rewrite(url);
        let response: NeoRFResponse = self.http.get(&target, None).await?;
        if !response.is_success() {
            return Err(NeoRFError::Unexpected {
                url: target,
                status: response.status,
            });
        }
        let parsed = response.json()?;
        Ok((parsed, response.body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modern_version_json() {
        let json = r#"{
            "id": "1.21.1",
            "type": "release",
            "mainClass": "net.minecraft.client.main.Main",
            "arguments": {
                "game": ["--username", "${auth_player_name}", {"rules": [{"action": "allow", "features": {"is_demo_user": true}}], "value": "--demo"}],
                "jvm": [{"rules": [{"action": "allow", "os": {"name": "osx"}}], "value": ["-XstartOnFirstThread"]}, "-cp", "${classpath}"]
            },
            "assetIndex": {"id": "17", "sha1": "a", "size": 1, "url": "u", "totalSize": 2},
            "assets": "17",
            "downloads": {"client": {"sha1": "c", "size": 3, "url": "cu"}},
            "libraries": [
                {"name": "org.lwjgl:lwjgl:3.3.3", "downloads": {"artifact": {"path": "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar", "sha1": "l", "size": 4, "url": "lu"}}},
                {"name": "org.lwjgl:lwjgl:3.3.3:natives-macos-arm64", "downloads": {"artifact": {"path": "p", "sha1": "n", "size": 5, "url": "nu"}}, "rules": [{"action": "allow", "os": {"name": "osx"}}]}
            ],
            "javaVersion": {"component": "java-runtime-delta", "majorVersion": 21},
            "logging": {"client": {"argument": "-Dlog4j.configurationFile=${path}", "file": {"id": "client-1.12.xml", "sha1": "x", "size": 6, "url": "xu"}, "type": "log4j2-xml"}}
        }"#;
        let version: NeoRFVersionJson = serde_json::from_str(json).unwrap();
        assert_eq!(version.main_class, "net.minecraft.client.main.Main");
        let args = version.arguments.unwrap();
        assert_eq!(args.game.len(), 3);
        assert!(matches!(&args.jvm[0], NeoRFArgument::Conditional { .. }));
        assert_eq!(version.libraries[1].rules.as_ref().unwrap().len(), 1);
        assert_eq!(
            version.java_version.unwrap().component,
            "java-runtime-delta"
        );
        assert!(version.downloads.contains_key("client"));
    }

    #[test]
    fn parses_legacy_version_json() {
        let json = r#"{
            "id": "1.12.2",
            "type": "release",
            "mainClass": "net.minecraft.client.main.Main",
            "minecraftArguments": "--username ${auth_player_name} --version ${version_name}",
            "assets": "1.12",
            "downloads": {"client": {"sha1": "c", "size": 3, "url": "cu"}},
            "libraries": [
                {"name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.4-nightly-20150209",
                 "natives": {"linux": "natives-linux", "windows": "natives-windows", "osx": "natives-osx"},
                 "downloads": {"classifiers": {"natives-osx": {"path": "p", "sha1": "s", "size": 1, "url": "u"}}},
                 "extract": {"exclude": ["META-INF/"]}}
            ]
        }"#;
        let version: NeoRFVersionJson = serde_json::from_str(json).unwrap();
        assert!(version.arguments.is_none());
        assert!(version.minecraft_arguments.is_some());
        let lib = &version.libraries[0];
        assert_eq!(lib.natives.as_ref().unwrap()["osx"], "natives-osx");
        assert_eq!(lib.extract.as_ref().unwrap().exclude, vec!["META-INF/"]);
    }

    #[test]
    fn resolves_manifest_aliases() {
        let manifest = NeoRFVersionManifest {
            latest: NeoRFLatestVersions {
                release: "1.21.1".into(),
                snapshot: "24w33a".into(),
            },
            versions: vec![],
        };
        assert_eq!(manifest.resolve_id("latest_release"), "1.21.1");
        assert_eq!(manifest.resolve_id("latest_snapshot"), "24w33a");
        assert_eq!(manifest.resolve_id("1.20.1"), "1.20.1");
    }

    #[test]
    fn asset_object_paths() {
        let object = NeoRFAssetObject {
            hash: "abcdef0123".into(),
            size: 1,
        };
        assert_eq!(object.relative_path(), "ab/abcdef0123");
        assert_eq!(
            object.url(),
            "https://resources.download.minecraft.net/ab/abcdef0123"
        );
    }
}
