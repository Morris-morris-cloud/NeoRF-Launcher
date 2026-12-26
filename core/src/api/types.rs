use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFVersionSummary {
    pub id: String,
    pub kind: String,
    pub url: String,
    pub sha1: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFVersionManifestView {
    pub latest_release: String,
    pub latest_snapshot: String,
    pub versions: Vec<NeoRFVersionSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFVersionDetail {
    pub id: String,
    pub kind: String,
    pub main_class: String,
    pub inherits_from: Option<String>,
    pub asset_index_id: Option<String>,
    pub assets: Option<String>,
    pub java_component: Option<String>,
    pub java_major_version: Option<u32>,
    pub is_old: bool,
    pub library_count: usize,
    pub raw: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NeoRFLoaderKindView {
    Forge,
    NeoForge,
    Fabric,
    LegacyFabric,
    Quilt,
}

impl NeoRFLoaderKindView {
    #[flutter_rust_bridge::frb(ignore)]
    pub fn to_core(&self) -> crate::foundation::options::NeoRFLoaderKind {
        use crate::foundation::options::NeoRFLoaderKind;
        match self {
            Self::Forge => NeoRFLoaderKind::Forge,
            Self::NeoForge => NeoRFLoaderKind::NeoForge,
            Self::Fabric => NeoRFLoaderKind::Fabric,
            Self::LegacyFabric => NeoRFLoaderKind::LegacyFabric,
            Self::Quilt => NeoRFLoaderKind::Quilt,
        }
    }

    pub fn name(&self) -> String {
        match self {
            Self::Forge => "forge",
            Self::NeoForge => "neoforge",
            Self::Fabric => "fabric",
            Self::LegacyFabric => "legacyfabric",
            Self::Quilt => "quilt",
        }
        .to_owned()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFLoaderBuild {
    pub version: String,
    pub stable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFAccountView {
    pub access_token: String,
    pub client_token: String,
    pub uuid: String,
    pub name: String,
    pub refresh_token: Option<String>,
    pub user_properties: String,
    pub kind: String,
    pub online: Option<bool>,
    pub access_token_expires_in: Option<u64>,
    pub demo: bool,
    pub ownership: String,
    pub entitlements: Vec<String>,
    pub xuid: Option<String>,
    pub gamertag: Option<String>,
    pub age_group: Option<String>,
    pub skins: Vec<NeoRFSkinView>,
    pub capes: Vec<NeoRFCapeView>,
    pub client_id: Option<String>,
    pub az_user_id: Option<String>,
    pub az_banned: Option<bool>,
    pub az_money: Option<f64>,
    pub az_verified: Option<bool>,
    pub json: String,
    pub account_id: String,
    pub provider: String,
    pub server_name: Option<String>,
    pub server_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFSkinView {
    pub id: Option<String>,
    pub state: Option<String>,
    pub url: String,
    pub variant: Option<String>,
    pub alias: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFCapeView {
    pub id: Option<String>,
    pub state: Option<String>,
    pub url: String,
    pub alias: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFDeviceCodeInfo {
    pub user_code: String,
    pub verification_uri: String,
    pub verification_uri_complete: String,
    pub message: String,
    pub expires_in: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFAuthServerView {
    pub api_root: String,
    pub server_name: String,
    pub homepage: Option<String>,
    pub register: Option<String>,
    pub non_email_login: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFProfileView {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFPlayerSampleView {
    pub name: String,
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFServerStatusView {
    pub error: bool,
    pub ms: u64,
    pub version: String,
    pub players_connect: u64,
    pub players_max: u64,
    pub protocol: Option<i64>,
    pub description: Option<String>,
    pub favicon: Option<String>,
    pub players: Vec<NeoRFPlayerSampleView>,
    pub legacy: bool,
}

impl From<crate::network::NeoRFServerStatus> for NeoRFServerStatusView {
    fn from(value: crate::network::NeoRFServerStatus) -> Self {
        Self {
            error: value.error,
            ms: value.ms,
            version: value.version,
            players_connect: value.players_connect,
            players_max: value.players_max,
            protocol: value.protocol,
            description: value.description,
            favicon: value.favicon,
            players: value
                .players
                .into_iter()
                .map(|player| NeoRFPlayerSampleView {
                    name: player.name,
                    id: player.id,
                })
                .collect(),
            legacy: value.legacy,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFLaunchOptionsView {
    pub root: String,
    pub version: String,
    pub instance: Option<String>,
    pub url: Option<String>,

    pub loader_kind: Option<NeoRFLoaderKindView>,
    pub loader_build: String,
    pub loader_path: String,
    pub loader_enable: bool,

    pub mcp: Option<String>,
    pub verify: bool,
    pub ignored: Vec<String>,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,

    pub java_path: Option<String>,
    pub java_version: Option<String>,
    pub java_kind: Option<String>,

    pub memory_min: String,
    pub memory_max: String,

    pub screen_width: Option<u32>,
    pub screen_height: Option<u32>,
    pub fullscreen: bool,

    pub download_concurrency: u32,
    pub timeout_secs: u64,
    pub intel_enabled_mac: bool,
    pub ignore_log4j: bool,
    pub bypass_offline: bool,
    pub detached: bool,
    pub download_source: Option<String>,
}

impl NeoRFLaunchOptionsView {
    #[flutter_rust_bridge::frb(ignore)]
    pub fn to_core(&self) -> crate::foundation::options::NeoRFLaunchOptions {
        use crate::foundation::options::NeoRFLaunchOptions;
        use std::path::PathBuf;
        use std::time::Duration;

        let mut options = NeoRFLaunchOptions::new(PathBuf::from(&self.root), self.version.clone());
        options.instance = self.instance.clone().filter(|s| !s.is_empty());
        options.url = self.url.clone().filter(|s| !s.is_empty());
        options.detached = self.detached;
        options.download_source = self
            .download_source
            .as_deref()
            .and_then(crate::loader::NeoRFDownloadSource::parse)
            .unwrap_or(crate::loader::NeoRFDownloadSource::Official);
        options.intel_enabled_mac = self.intel_enabled_mac;
        options.ignore_log4j = self.ignore_log4j;
        options.bypass_offline = self.bypass_offline;
        options.download_concurrency = self.download_concurrency.max(1) as usize;
        options.verify = self.verify;
        options.ignored = self.ignored.clone();
        options.jvm_args = self.jvm_args.clone();
        options.game_args = self.game_args.clone();
        options.mcp = self.mcp.clone().filter(|s| !s.is_empty());
        options.timeout = Duration::from_secs(self.timeout_secs.max(1));

        options.loader.enable = self.loader_enable;
        options.loader.kind = self.loader_kind.as_ref().map(|kind| kind.to_core());
        options.loader.build = if self.loader_build.trim().is_empty() {
            "latest".to_owned()
        } else {
            self.loader_build.clone()
        };
        options.loader.path = if self.loader_path.trim().is_empty() {
            "./loader".to_owned()
        } else {
            self.loader_path.clone()
        };

        options.java.path = self
            .java_path
            .clone()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        options.java.version = self.java_version.clone().filter(|s| !s.is_empty());
        options.java.kind = self.java_kind.clone().filter(|s| !s.is_empty());

        options.memory.min = if self.memory_min.trim().is_empty() {
            "1G".to_owned()
        } else {
            self.memory_min.clone()
        };
        options.memory.max = if self.memory_max.trim().is_empty() {
            "2G".to_owned()
        } else {
            self.memory_max.clone()
        };

        options.screen.width = self.screen_width;
        options.screen.height = self.screen_height;
        options.screen.fullscreen = self.fullscreen;

        options
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NeoRFLaunchEventView {
    AccountUpdated {
        account: NeoRFAccountView,
    },
    Progress {
        downloaded: u64,
        total: u64,
        element: String,
    },
    Check {
        checked: u32,
        total: u32,
        element: String,
    },
    Resolve {
        done: u32,
        total: u32,
    },
    Prepare {
        phase: String,
    },
    Speed {
        bytes_per_sec: f64,
    },
    Estimated {
        seconds: f64,
    },
    Extract {
        element: String,
    },
    Patch {
        line: String,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFLaunchHandleView {
    pub pid: u32,
    pub command: Vec<String>,
    pub working_dir: String,
    pub main_class: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFProcessStatusView {
    pub running: bool,
    pub exit_code: Option<i32>,
    pub stopping: bool,
    pub starting: bool,
    pub exit_reason: Option<String>,
    pub message: Option<String>,
    pub pid: Option<u32>,
    pub instance_id: Option<String>,
    pub stage: Option<String>,
    pub log_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFGameLogPage {
    pub session_id: u64,
    pub lines: Vec<String>,
    pub next_offset: u64,
    pub reset: bool,
}
