mod archive;
mod fabric;
mod forgelike;
mod mirrors;
mod patcher;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::foundation::cancel::NeoRFCancelToken;
use crate::foundation::events::{NeoRFEvent, NeoRFEventHandler};
use crate::foundation::options::NeoRFLoaderKind;
use crate::network::{self, NeoRFDownloader, NeoRFHttpClient};
use crate::providers::launchermeta::{NeoRFArgument, NeoRFLibrary};
use crate::providers::{fabric as fabric_meta, forge as forge_meta, neoforge as neoforge_meta};

pub use forgelike::NeoRFFlavor;
pub mod source_mapper;
pub use source_mapper::NeoRFDownloadSource;

#[derive(Debug, Clone)]
pub struct NeoRFInstallConfig {
    pub kind: NeoRFLoaderKind,
    pub minecraft_version: String,
    pub build: String,
    pub loader_dir: PathBuf,
    pub java_path: PathBuf,
    pub minecraft_jar: PathBuf,
    pub minecraft_json: PathBuf,
    pub concurrency: usize,
    pub timeout: Duration,
    pub source: NeoRFDownloadSource,
    pub fallback_sources: bool,
    pub downloads: NeoRFDownloader,
}

#[derive(Debug, Clone)]
pub struct NeoRFLoaderJson {
    pub raw: serde_json::Value,
    pub id: Option<String>,
    pub main_class: Option<String>,
    pub inherits_from: Option<String>,
    pub minecraft_arguments: Option<String>,
    pub game_arguments: Vec<String>,
    pub jvm_arguments: Vec<String>,
    pub libraries: Vec<NeoRFLibrary>,
    pub loader_dir: PathBuf,
}

#[derive(Debug, Clone)]
pub struct NeoRFInstalledLoader {
    pub json: NeoRFLoaderJson,
    pub version: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct NeoRFLoaderJsonView {
    #[serde(default)]
    id: Option<String>,
    #[serde(rename = "mainClass", default)]
    main_class: Option<String>,
    #[serde(rename = "inheritsFrom", default)]
    inherits_from: Option<String>,
    #[serde(rename = "minecraftArguments", default)]
    minecraft_arguments: Option<String>,
    #[serde(default)]
    arguments: Option<NeoRFLoaderArguments>,
    #[serde(default)]
    libraries: Vec<NeoRFLibrary>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct NeoRFLoaderArguments {
    #[serde(default)]
    game: Vec<NeoRFArgument>,
    #[serde(default)]
    jvm: Vec<NeoRFArgument>,
}

impl NeoRFLoaderJson {
    pub fn from_value(raw: serde_json::Value, loader_dir: PathBuf) -> Result<Self, NeoRFError> {
        let view: NeoRFLoaderJsonView = serde_json::from_value(raw.clone())?;
        let arguments = view.arguments.unwrap_or_default();
        Ok(Self {
            raw,
            id: view.id,
            main_class: view.main_class,
            inherits_from: view.inherits_from,
            minecraft_arguments: view.minecraft_arguments,
            game_arguments: neorf_plain_strings(&arguments.game),
            jvm_arguments: neorf_plain_strings(&arguments.jvm),
            libraries: view.libraries,
            loader_dir,
        })
    }
}

fn neorf_plain_strings(arguments: &[NeoRFArgument]) -> Vec<String> {
    arguments
        .iter()
        .filter_map(|argument| match argument {
            NeoRFArgument::Plain(value) => Some(value.clone()),
            NeoRFArgument::Conditional { .. } => None,
        })
        .collect()
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct NeoRFInstallSection {
    #[serde(default)]
    pub libraries: Vec<NeoRFLibrary>,
    #[serde(default)]
    pub processors: Vec<NeoRFProcessor>,
    #[serde(default)]
    pub data: HashMap<String, NeoRFDataEntry>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(rename = "filePath", default)]
    pub file_path: Option<String>,
    #[serde(default)]
    pub json: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFProcessor {
    pub jar: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub classpath: Vec<String>,
    #[serde(default)]
    pub sides: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFDataEntry {
    #[serde(default)]
    pub client: String,
    #[serde(default)]
    pub server: String,
}

#[derive(Debug, thiserror::Error)]
pub enum NeoRFError {
    #[error("下载已取消")]
    Cancelled,
    #[error(transparent)]
    Network(#[from] network::NeoRFError),
    #[error(transparent)]
    Forge(#[from] forge_meta::NeoRFError),
    #[error(transparent)]
    NeoForge(#[from] neoforge_meta::NeoRFError),
    #[error(transparent)]
    Fabric(#[from] fabric_meta::NeoRFError),
    #[error("{0}")]
    Unsupported(String),
    #[error("{0}")]
    Invalid(String),
    #[error("invalid json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("io error on {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to read archive {path}: {source}")]
    Zip {
        path: String,
        #[source]
        source: zip::result::ZipError,
    },
    #[error("background task failed: {0}")]
    Join(#[from] tokio::task::JoinError),
}

pub async fn neorf_install(
    http: &NeoRFHttpClient,
    config: &NeoRFInstallConfig,
    events: &NeoRFEventHandler,
    cancel: &NeoRFCancelToken,
) -> Result<NeoRFInstalledLoader, NeoRFError> {
    if cancel.is_cancelled() {
        return Err(NeoRFError::Cancelled);
    }
    let install = async {
        match config.kind {
            NeoRFLoaderKind::Forge => {
                forgelike::neorf_install(http, config, NeoRFFlavor::Forge, events, cancel).await
            }
            NeoRFLoaderKind::NeoForge => {
                forgelike::neorf_install(http, config, NeoRFFlavor::NeoForge, events, cancel).await
            }
            NeoRFLoaderKind::Fabric | NeoRFLoaderKind::LegacyFabric | NeoRFLoaderKind::Quilt => {
                fabric::neorf_install(http, config, events, cancel).await
            }
        }
    };
    tokio::select! {
        biased;
        _ = cancel.cancelled() => Err(NeoRFError::Cancelled),
        result = install => result,
    }
}

pub(crate) fn neorf_patch_libraries(
    json: &mut NeoRFLoaderJson,
    platform: crate::foundation::os::NeoRFPlatform,
) {
    json.libraries = crate::resolver::patches::neorf_apply(&json.libraries, platform);
}

pub(crate) fn neorf_write_version_files(
    loader_dir: &Path,
    id: &str,
    json: &serde_json::Value,
) -> Result<(), NeoRFError> {
    let destination = loader_dir.join("versions").join(id);
    std::fs::create_dir_all(&destination).map_err(|source| neorf_io_error(&destination, source))?;
    let json_path = destination.join(format!("{id}.json"));
    let content = serde_json::to_string_pretty(json)?;
    std::fs::write(&json_path, content).map_err(|source| neorf_io_error(&json_path, source))?;
    Ok(())
}

/// Older NEORF builds copied the Minecraft client jar into the loader's
/// version directory as an unused placeholder. It was never the loader jar.
/// Remove only an exact copy so a real user file is never touched.
pub(crate) fn neorf_remove_client_placeholder(
    loader_dir: &Path,
    id: &str,
    minecraft_jar: &Path,
) -> Result<(), NeoRFError> {
    let placeholder = loader_dir
        .join("versions")
        .join(id)
        .join(format!("{id}.jar"));
    if !placeholder.is_file() {
        return Ok(());
    }
    let (Ok(copied), Ok(client)) = (
        std::fs::metadata(&placeholder),
        std::fs::metadata(minecraft_jar),
    ) else {
        return Ok(());
    };
    if copied.len() != client.len() {
        return Ok(());
    }
    let copied_hash = crate::foundation::hash::neorf_sha1_file(&placeholder)
        .map_err(|source| neorf_io_error(&placeholder, source))?;
    let client_hash = crate::foundation::hash::neorf_sha1_file(minecraft_jar)
        .map_err(|source| neorf_io_error(minecraft_jar, source))?;
    if copied_hash.eq_ignore_ascii_case(&client_hash) {
        std::fs::remove_file(&placeholder)
            .map_err(|source| neorf_io_error(&placeholder, source))?;
    }
    Ok(())
}

pub(crate) fn neorf_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), NeoRFError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| neorf_io_error(parent, source))?;
    }
    std::fs::write(path, bytes).map_err(|source| neorf_io_error(path, source))
}

pub(crate) fn neorf_io_error(path: &Path, source: std::io::Error) -> NeoRFError {
    NeoRFError::Io {
        path: path.display().to_string(),
        source,
    }
}

pub(crate) fn neorf_emit(events: &NeoRFEventHandler, event: NeoRFEvent) {
    events(event);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fabric_profile_json() {
        let raw: serde_json::Value = serde_json::from_str(
            r#"{
            "id": "fabric-loader-0.16.9-1.20.1",
            "inheritsFrom": "1.20.1",
            "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
            "arguments": {"game": [], "jvm": ["-DFabricMcEmu= net.minecraft.client.main.Main "]},
            "libraries": [{"name": "org.ow2.asm:asm:9.7.1", "url": "https://maven.fabricmc.net/", "sha1": "x", "size": 1}]
        }"#,
        )
        .unwrap();
        let json = NeoRFLoaderJson::from_value(raw, PathBuf::from("/root/loader")).unwrap();
        assert_eq!(json.id.as_deref(), Some("fabric-loader-0.16.9-1.20.1"));
        assert_eq!(
            json.jvm_arguments,
            vec!["-DFabricMcEmu= net.minecraft.client.main.Main "]
        );
        assert!(json.game_arguments.is_empty());
        assert_eq!(
            json.libraries[0].url.as_deref(),
            Some("https://maven.fabricmc.net/")
        );
    }

    #[test]
    fn parses_old_forge_version_info() {
        let raw: serde_json::Value = serde_json::from_str(
            r#"{
            "id": "1.7.10-Forge10.13.4.1614-1.7.10",
            "mainClass": "net.minecraft.launchwrapper.Launch",
            "minecraftArguments": "--username ${auth_player_name} --tweakClass cpw.mods.fml.common.launcher.FMLTweaker",
            "jar": "1.7.10",
            "libraries": [{"name": "net.minecraftforge:forge:1.7.10-10.13.4.1614-1.7.10", "url": "https://maven.minecraftforge.net/"}, {"name": "net.minecraft:launchwrapper:1.12"}]
        }"#,
        )
        .unwrap();
        let json = NeoRFLoaderJson::from_value(raw, PathBuf::from("/root")).unwrap();
        assert!(json.minecraft_arguments.is_some());
        assert_eq!(json.libraries.len(), 2);
        assert!(json.libraries[1].downloads.is_none());
    }

    #[test]
    fn loader_jna_is_upgraded_on_macos() {
        let raw: serde_json::Value = serde_json::from_str(
            r#"{
            "id": "1.18.2-forge-40.3.12",
            "mainClass": "cpw.mods.bootstraplauncher.BootstrapLauncher",
            "arguments": {"game": [], "jvm": ["-DmergeModules=jna-5.12.1.jar,jna-platform-5.12.1.jar,java-objc-bridge-1.0.0.jar"]},
            "libraries": [
                {"name": "net.java.dev.jna:jna:5.12.1", "downloads": {"artifact": {"path": "net/java/dev/jna/jna/5.12.1/jna-5.12.1.jar", "sha1": "a", "size": 1, "url": "https://maven.minecraftforge.net/net/java/dev/jna/jna/5.12.1/jna-5.12.1.jar"}}},
                {"name": "net.java.dev.jna:jna-platform:5.12.1", "downloads": {"artifact": {"path": "net/java/dev/jna/jna-platform/5.12.1/jna-platform-5.12.1.jar", "sha1": "b", "size": 1, "url": "https://maven.minecraftforge.net/net/java/dev/jna/jna-platform/5.12.1/jna-platform-5.12.1.jar"}}},
                {"name": "ca.weblite:java-objc-bridge:1.0.0"}
            ]
        }"#,
        )
        .unwrap();
        let mut json = NeoRFLoaderJson::from_value(raw.clone(), PathBuf::from("/root")).unwrap();
        neorf_patch_libraries(&mut json, crate::foundation::os::NeoRFPlatform::MacOs);
        let names: Vec<&str> = json.libraries.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "net.java.dev.jna:jna:5.13.0",
                "net.java.dev.jna:jna-platform:5.13.0",
                "ca.weblite:java-objc-bridge:1.0.0"
            ]
        );
        assert_eq!(json.raw, raw);

        let mut windows = NeoRFLoaderJson::from_value(raw, PathBuf::from("/root")).unwrap();
        neorf_patch_libraries(&mut windows, crate::foundation::os::NeoRFPlatform::Windows);
        assert_eq!(windows.libraries[0].name, "net.java.dev.jna:jna:5.12.1");
    }
}
