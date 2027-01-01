use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use crate::loader::source_mapper::NeoRFDownloadSource;

pub const NEORF_MIN_CONCURRENCY: usize = 1;
pub const NEORF_MAX_CONCURRENCY: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NeoRFLoaderKind {
    Forge,
    NeoForge,
    Fabric,
    LegacyFabric,
    Quilt,
}

impl NeoRFLoaderKind {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "forge" => Some(Self::Forge),
            "neoforge" => Some(Self::NeoForge),
            "fabric" => Some(Self::Fabric),
            "legacyfabric" => Some(Self::LegacyFabric),
            "quilt" => Some(Self::Quilt),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Forge => "forge",
            Self::NeoForge => "neoforge",
            Self::Fabric => "fabric",
            Self::LegacyFabric => "legacyfabric",
            Self::Quilt => "quilt",
        }
    }
}

impl fmt::Display for NeoRFLoaderKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[derive(Debug, Clone)]
pub struct NeoRFLoaderOptions {
    pub path: String,
    pub kind: Option<NeoRFLoaderKind>,
    pub build: String,
    pub enable: bool,
}

impl Default for NeoRFLoaderOptions {
    fn default() -> Self {
        Self {
            path: "./loader".to_owned(),
            kind: None,
            build: "latest".to_owned(),
            enable: false,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct NeoRFJavaOptions {
    pub path: Option<PathBuf>,
    pub version: Option<String>,
    pub kind: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct NeoRFScreenOptions {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fullscreen: bool,
}

#[derive(Debug, Clone)]
pub struct NeoRFMemoryOptions {
    pub min: String,
    pub max: String,
}

impl Default for NeoRFMemoryOptions {
    fn default() -> Self {
        Self {
            min: "1G".to_owned(),
            max: "2G".to_owned(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct NeoRFLaunchOptions {
    pub url: Option<String>,
    pub root: PathBuf,
    pub version: String,
    pub instance: Option<String>,
    pub download_source: NeoRFDownloadSource,
    pub detached: bool,
    pub intel_enabled_mac: bool,
    pub ignore_log4j: bool,
    pub download_concurrency: usize,
    pub bypass_offline: bool,
    pub loader: NeoRFLoaderOptions,
    pub mcp: Option<String>,
    pub verify: bool,
    pub ignored: Vec<String>,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,
    pub java: NeoRFJavaOptions,
    pub screen: NeoRFScreenOptions,
    pub memory: NeoRFMemoryOptions,
    pub timeout: Duration,
}

impl NeoRFLaunchOptions {
    pub fn new(root: impl Into<PathBuf>, version: impl Into<String>) -> Self {
        let root: PathBuf = root.into();
        let root = std::path::absolute(&root).unwrap_or(root);
        let root = neorf_simplify_path(&root);
        Self {
            url: None,
            root,
            version: version.into(),
            instance: None,
            download_source: NeoRFDownloadSource::Official,
            detached: false,
            intel_enabled_mac: false,
            ignore_log4j: false,
            download_concurrency: 5,
            bypass_offline: false,
            loader: NeoRFLoaderOptions::default(),
            mcp: None,
            verify: false,
            ignored: Vec::new(),
            jvm_args: Vec::new(),
            game_args: Vec::new(),
            java: NeoRFJavaOptions::default(),
            screen: NeoRFScreenOptions::default(),
            memory: NeoRFMemoryOptions::default(),
            timeout: Duration::from_secs(10),
        }
    }

    pub fn concurrency(&self) -> usize {
        self.download_concurrency
            .clamp(NEORF_MIN_CONCURRENCY, NEORF_MAX_CONCURRENCY)
    }

    pub fn game_dir(&self) -> PathBuf {
        match &self.instance {
            Some(instance) => self.root.join("instances").join(instance),
            None => self.root.clone(),
        }
    }

    pub fn loader_dir(&self) -> PathBuf {
        match &self.instance {
            Some(instance) => neorf_join_normalized(
                &self.root.join("instances").join(instance),
                &self.loader.path,
            ),
            None => neorf_join_normalized(&self.root, &self.loader.path),
        }
    }

    pub fn natives_dir(&self, version_id: &str) -> PathBuf {
        match &self.instance {
            Some(_) => self.game_dir().join("natives"),
            None => self.root.join("versions").join(version_id).join("natives"),
        }
    }

    pub fn loader_kind(&self) -> Option<NeoRFLoaderKind> {
        self.loader.kind
    }

    pub fn loader_build(&self) -> String {
        self.loader.build.to_ascii_lowercase()
    }

    pub fn mcp_path(&self) -> Option<PathBuf> {
        let mcp = self.mcp.as_ref()?;
        Some(match &self.instance {
            Some(instance) => {
                neorf_join_normalized(&self.root.join("instances").join(instance), mcp)
            }
            None => neorf_join_normalized(&self.root, mcp),
        })
    }
}

#[cfg(windows)]
pub fn neorf_simplify_path(path: &Path) -> PathBuf {
    use std::ffi::OsString;
    use std::path::Prefix;

    let mut components = path.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return path.to_path_buf();
    };
    let mut out = match prefix.kind() {
        Prefix::VerbatimDisk(disk) => PathBuf::from(format!("{}:\\", disk as char)),
        Prefix::VerbatimUNC(server, share) => {
            let mut base = OsString::from(r"\\");
            base.push(server);
            base.push(r"\");
            base.push(share);
            base.push(r"\");
            PathBuf::from(base)
        }
        _ => return path.to_path_buf(),
    };
    for component in components {
        match component {
            Component::Normal(part) => out.push(part),
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir | Component::RootDir | Component::Prefix(_) => {}
        }
    }
    out
}

#[cfg(not(windows))]
pub fn neorf_simplify_path(path: &Path) -> PathBuf {
    path.to_path_buf()
}

pub fn neorf_join_normalized(base: &Path, relative: &str) -> PathBuf {
    let mut out = base.to_path_buf();
    for component in Path::new(relative).components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir | Component::RootDir | Component::Prefix(_) => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_loader_kinds() {
        assert_eq!(
            NeoRFLoaderKind::parse("Forge"),
            Some(NeoRFLoaderKind::Forge)
        );
        assert_eq!(
            NeoRFLoaderKind::parse("legacyfabric"),
            Some(NeoRFLoaderKind::LegacyFabric)
        );
        assert_eq!(NeoRFLoaderKind::parse("nope"), None);
    }

    #[test]
    fn joins_like_node_path_join() {
        let base = Path::new("/root");
        assert_eq!(
            neorf_join_normalized(base, "./loader"),
            PathBuf::from("/root/loader")
        );
        assert_eq!(neorf_join_normalized(base, "./"), PathBuf::from("/root"));
        assert_eq!(
            neorf_join_normalized(base, "loader/forge"),
            PathBuf::from("/root/loader/forge")
        );
        assert_eq!(
            neorf_join_normalized(base, "/abs"),
            PathBuf::from("/root/abs")
        );
    }

    #[test]
    fn simplify_keeps_regular_paths() {
        assert_eq!(
            neorf_simplify_path(Path::new("/root/minecraft")),
            PathBuf::from("/root/minecraft")
        );
        assert_eq!(
            neorf_simplify_path(Path::new("relative")),
            PathBuf::from("relative")
        );
    }

    #[cfg(windows)]
    #[test]
    fn simplify_strips_windows_verbatim_prefixes() {
        assert_eq!(
            neorf_simplify_path(Path::new(r"\\?\C:\Users\me\data\minecraft")),
            PathBuf::from(r"C:\Users\me\data\minecraft")
        );
        assert_eq!(
            neorf_simplify_path(Path::new(r"\\?\UNC\server\share\minecraft")),
            PathBuf::from(r"\\server\share\minecraft")
        );
        assert_eq!(
            neorf_simplify_path(Path::new(r"C:\Users\me\data")),
            PathBuf::from(r"C:\Users\me\data")
        );
        let options = NeoRFLaunchOptions::new(r"\\?\C:\Users\me\data\minecraft", "1.12.2");
        assert_eq!(options.root, PathBuf::from(r"C:\Users\me\data\minecraft"));
        assert!(!options.root.display().to_string().starts_with(r"\\?\"));
    }

    #[test]
    fn directories_follow_instance_and_loader_options() {
        let mut options = NeoRFLaunchOptions::new("/root", "1.20.1");
        let root = options.root.clone();
        assert_eq!(options.game_dir(), root);
        assert_eq!(options.loader_dir(), root.join("loader"));
        options.instance = Some("hypixel".into());
        options.loader.path = "./".into();
        options.mcp = Some("mcp.jar".into());
        let instance = root.join("instances").join("hypixel");
        assert_eq!(options.game_dir(), instance);
        assert_eq!(options.loader_dir(), instance);
        assert_eq!(options.mcp_path(), Some(instance.join("mcp.jar")));
        assert_eq!(options.concurrency(), 5);
    }
}
