use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NeoRFDownloadSource {
    Auto,
    Official,
    Bmclapi,
    Hkmirror,
}

impl NeoRFDownloadSource {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "official" | "mojang" => Some(Self::Official),
            "bmclapi" => Some(Self::Bmclapi),
            "hkmirror" | "hkmc" => Some(Self::Hkmirror),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Official => "official",
            Self::Bmclapi => "bmclapi",
            Self::Hkmirror => "hkmirror",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "自动选择",
            Self::Official => "官方源",
            Self::Bmclapi => "BMCLAPI",
            Self::Hkmirror => "HKMirror",
        }
    }

    pub fn fallback_chain() -> [NeoRFDownloadSource; 3] {
        [Self::Bmclapi, Self::Hkmirror, Self::Official]
    }

    pub fn candidates(self) -> Vec<NeoRFDownloadSource> {
        match self {
            Self::Auto => Self::fallback_chain().to_vec(),
            other => vec![other],
        }
    }
}

impl Default for NeoRFDownloadSource {
    fn default() -> Self {
        Self::Auto
    }
}

impl NeoRFDownloadSource {
    pub fn max_concurrency(self) -> usize {
        crate::foundation::options::NEORF_MAX_CONCURRENCY
    }

    pub fn rate_limit_backoff_millis(self) -> u64 {
        match self {
            Self::Official => 500,
            Self::Auto | Self::Bmclapi | Self::Hkmirror => 1500,
        }
    }

    pub fn requests_per_second(self) -> u32 {
        0
    }
}

pub const NEORF_OFFICIAL_LAUNCHER_META: &str = "https://launchermeta.mojang.com";
pub const NEORF_OFFICIAL_PISTON_META: &str = "https://piston-meta.mojang.com";
pub const NEORF_OFFICIAL_PISTON_DATA: &str = "https://piston-data.mojang.com";
pub const NEORF_OFFICIAL_LAUNCHER: &str = "https://launcher.mojang.com";
pub const NEORF_OFFICIAL_ASSETS: &str = "https://resources.download.minecraft.net";
pub const NEORF_OFFICIAL_LIBRARIES: &str = "https://libraries.minecraft.net";
pub const NEORF_OFFICIAL_MAVEN_CENTRAL: &str = "https://repo1.maven.org/maven2";
pub const NEORF_OFFICIAL_FORGE_MAVEN: &str = "https://maven.minecraftforge.net";
pub const NEORF_OFFICIAL_FORGE_FILES: &str = "https://files.minecraftforge.net";
pub const NEORF_OFFICIAL_NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases";
pub const NEORF_OFFICIAL_FABRIC_META: &str = "https://meta.fabricmc.net";
pub const NEORF_OFFICIAL_LEGACY_FABRIC_META: &str = "https://meta.legacyfabric.net";
pub const NEORF_OFFICIAL_QUILT_META: &str = "https://meta.quiltmc.org";
pub const NEORF_OFFICIAL_FABRIC_MAVEN: &str = "https://maven.fabricmc.net";

pub const NEORF_BMCLAPI_ROOT: &str = "https://bmclapi2.bangbang93.com";

pub const NEORF_HKMIRROR_ROOT: &str = "https://mirror.hkmc.online";

#[derive(Debug, Clone, Copy)]
pub struct NeoRFSourceMapper {
    source: NeoRFDownloadSource,
    automatic: bool,
}

impl NeoRFSourceMapper {
    pub fn new(source: NeoRFDownloadSource) -> Self {
        Self {
            source,
            automatic: source == NeoRFDownloadSource::Auto,
        }
    }

    pub fn automatic(source: NeoRFDownloadSource) -> Self {
        Self {
            source,
            automatic: true,
        }
    }

    pub fn with_fallbacks(mut self, enabled: bool) -> Self {
        self.automatic = enabled;
        self
    }

    pub fn source(&self) -> NeoRFDownloadSource {
        self.source
    }

    pub fn is_mirror(&self) -> bool {
        matches!(
            self.source,
            NeoRFDownloadSource::Bmclapi | NeoRFDownloadSource::Hkmirror
        )
    }

    fn mirror_root(&self) -> Option<&'static str> {
        match self.source {
            NeoRFDownloadSource::Bmclapi => Some(NEORF_BMCLAPI_ROOT),
            NeoRFDownloadSource::Hkmirror => Some(NEORF_HKMIRROR_ROOT),
            NeoRFDownloadSource::Auto => Some(NEORF_BMCLAPI_ROOT),
            NeoRFDownloadSource::Official => None,
        }
    }

    pub fn version_manifest_url(&self) -> String {
        let path = "/mc/game/version_manifest_v2.json";
        match self.source {
            NeoRFDownloadSource::Official => format!("{NEORF_OFFICIAL_LAUNCHER_META}{path}"),
            other => format!("{}{path}", neorf_other_root(other)),
        }
    }

    pub fn java_runtime_index_url(&self) -> String {
        const NEORF_PATH: &str =
            "/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";
        match self.source {
            NeoRFDownloadSource::Official => format!("{NEORF_OFFICIAL_LAUNCHER_META}{NEORF_PATH}"),
            other => format!("{}{NEORF_PATH}", neorf_other_root(other)),
        }
    }

    pub fn rewrite(&self, url: &str) -> String {
        let Some(root) = self.mirror_root() else {
            return url.to_owned();
        };
        if url.is_empty() {
            return url.to_owned();
        }
        if url.starts_with(NEORF_BMCLAPI_ROOT) || url.starts_with(NEORF_HKMIRROR_ROOT) {
            return url.to_owned();
        }

        if url.contains("/objects/") && url.ends_with(".xml") {
            return url.to_owned();
        }

        if let Some(rest) = neorf_strip_prefix_ci(url, NEORF_OFFICIAL_ASSETS) {
            return format!("{root}/assets{rest}");
        }

        if let Some(rest) = neorf_strip_prefix_ci(url, NEORF_OFFICIAL_LIBRARIES) {
            return format!("{root}/maven{rest}");
        }

        for base in [
            NEORF_OFFICIAL_PISTON_META,
            NEORF_OFFICIAL_PISTON_DATA,
            NEORF_OFFICIAL_LAUNCHER_META,
            NEORF_OFFICIAL_LAUNCHER,
        ] {
            if let Some(rest) = neorf_strip_prefix_ci(url, base) {
                return format!("{root}{rest}");
            }
        }

        if let Some(rest) = neorf_strip_prefix_ci(url, NEORF_OFFICIAL_FORGE_MAVEN) {
            return format!("{root}/maven{rest}");
        }

        if let Some(rest) = neorf_strip_prefix_ci(url, NEORF_OFFICIAL_FORGE_FILES) {
            return format!("{root}{rest}");
        }

        if let Some(rest) = neorf_strip_prefix_ci(url, NEORF_OFFICIAL_NEOFORGE_MAVEN) {
            return format!("{root}/maven{rest}");
        }

        if let Some(rest) = neorf_strip_prefix_ci(url, NEORF_OFFICIAL_FABRIC_MAVEN) {
            return format!("{root}/maven{rest}");
        }

        if let Some(rest) = neorf_strip_prefix_ci(url, NEORF_OFFICIAL_FABRIC_META) {
            return format!("{root}/fabric-meta{rest}");
        }
        if let Some(rest) = neorf_strip_prefix_ci(url, NEORF_OFFICIAL_LEGACY_FABRIC_META) {
            return format!("{root}/fabric-meta{rest}");
        }

        if let Some(rest) = neorf_strip_prefix_ci(url, NEORF_OFFICIAL_QUILT_META) {
            return format!("{root}/quilt-meta{rest}");
        }

        if let Some(rest) = neorf_strip_prefix_ci(url, NEORF_OFFICIAL_MAVEN_CENTRAL) {
            return format!("{root}/maven{rest}");
        }

        url.to_owned()
    }

    pub fn alternates(&self, url: &str) -> Vec<String> {
        if !self.automatic {
            return Vec::new();
        }
        let primary = self.rewrite(url);
        let mut out: Vec<String> = Vec::new();
        for candidate in NeoRFDownloadSource::fallback_chain() {
            let mapped = NeoRFSourceMapper::new(candidate).rewrite(url);
            if mapped != primary && !out.contains(&mapped) {
                out.push(mapped);
            }
        }
        out
    }
}

fn neorf_other_root(source: NeoRFDownloadSource) -> &'static str {
    match source {
        NeoRFDownloadSource::Bmclapi => NEORF_BMCLAPI_ROOT,
        NeoRFDownloadSource::Hkmirror => NEORF_HKMIRROR_ROOT,
        NeoRFDownloadSource::Auto | NeoRFDownloadSource::Official => NEORF_BMCLAPI_ROOT,
    }
}

pub async fn neorf_probe(
    http: &crate::network::NeoRFHttpClient,
    source: NeoRFDownloadSource,
) -> bool {
    neorf_probe_manifest(http, source).await.is_some()
}

/// Fetch and validate a candidate's manifest. Returning the body lets the
/// resolver reuse the winner instead of downloading the same manifest twice.
pub async fn neorf_probe_manifest(
    http: &crate::network::NeoRFHttpClient,
    source: NeoRFDownloadSource,
) -> Option<String> {
    let mapper = NeoRFSourceMapper::new(source);
    let url = mapper.version_manifest_url();
    let response = http.get(&url, None).await.ok()?;
    if !response.is_success() {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(&response.body).ok()?;
    value.get("versions")?.is_array().then_some(response.body)
}

/// Race all automatic candidates and return the first usable response along
/// with its manifest body. Explicit sources are returned untouched.
pub async fn neorf_resolve_source_with_manifest(
    http: &crate::network::NeoRFHttpClient,
    requested: NeoRFDownloadSource,
) -> (NeoRFDownloadSource, Option<String>) {
    if requested != NeoRFDownloadSource::Auto {
        return (requested, None);
    }
    // Race all candidates: wait for the first usable manifest rather than a
    // slow or unavailable candidate in a fixed order. Artifact transfers,
    // not metadata probes, decide whether a host is throttled; the downloader
    // rotates through all alternates when an actual 429 occurs.
    let candidates = NeoRFDownloadSource::fallback_chain();
    let mut probes = tokio::task::JoinSet::new();
    for candidate in candidates {
        let http = http.clone();
        probes.spawn(async move {
            neorf_probe_manifest(&http, candidate)
                .await
                .map(|body| (candidate, body))
        });
    }
    while let Some(joined) = probes.join_next().await {
        if let Ok(Some((winner, body))) = joined {
            probes.abort_all();
            return (winner, Some(body));
        }
    }
    (NeoRFDownloadSource::Official, None)
}

pub async fn neorf_resolve_source(
    http: &crate::network::NeoRFHttpClient,
    requested: NeoRFDownloadSource,
) -> NeoRFDownloadSource {
    neorf_resolve_source_with_manifest(http, requested).await.0
}

fn neorf_strip_prefix_ci<'a>(url: &'a str, prefix: &str) -> Option<&'a str> {
    if url.len() < prefix.len() {
        return None;
    }
    let (head, tail) = url.split_at(prefix.len());
    if head.eq_ignore_ascii_case(prefix) {
        Some(tail)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::NeoRFHttpClient;

    fn mirror() -> NeoRFSourceMapper {
        NeoRFSourceMapper::new(NeoRFDownloadSource::Bmclapi)
    }

    #[test]
    fn official_source_never_rewrites() {
        let official = NeoRFSourceMapper::new(NeoRFDownloadSource::Official);
        let url = "https://resources.download.minecraft.net/ab/abcdef";
        assert_eq!(official.rewrite(url), url);
    }

    #[test]
    fn fallback_chain_prefers_mirrors_then_official() {
        let chain = NeoRFDownloadSource::fallback_chain();
        assert_eq!(
            chain,
            [
                NeoRFDownloadSource::Bmclapi,
                NeoRFDownloadSource::Hkmirror,
                NeoRFDownloadSource::Official
            ]
        );
    }

    #[test]
    fn auto_expands_to_chain_and_specific_source_does_not() {
        assert_eq!(NeoRFDownloadSource::Auto.candidates().len(), 3);
        assert_eq!(
            NeoRFDownloadSource::Bmclapi.candidates(),
            vec![NeoRFDownloadSource::Bmclapi]
        );
        let url = "https://resources.download.minecraft.net/ab/cd";
        assert!(mirror().alternates(url).is_empty());
        assert_eq!(
            NeoRFSourceMapper::automatic(NeoRFDownloadSource::Bmclapi)
                .alternates(url)
                .len(),
            2
        );
        assert!(mirror().with_fallbacks(true).alternates(url).len() == 2);
    }

    #[test]
    fn hkmirror_rewrites_to_its_own_root() {
        let hk = NeoRFSourceMapper::new(NeoRFDownloadSource::Hkmirror);
        assert_eq!(
            hk.rewrite("https://resources.download.minecraft.net/ab/cd"),
            "https://mirror.hkmc.online/assets/ab/cd"
        );
        assert_eq!(
            hk.rewrite("https://libraries.minecraft.net/a/b.jar"),
            "https://mirror.hkmc.online/maven/a/b.jar"
        );
    }

    #[test]
    fn rewrite_accepts_either_mirror_as_already_mapped() {
        let bm = NeoRFSourceMapper::new(NeoRFDownloadSource::Bmclapi);
        let hk_url = "https://mirror.hkmc.online/assets/ab/cd";
        assert_eq!(bm.rewrite(hk_url), hk_url);
    }

    #[test]
    fn parse_accepts_auto_and_mirrors() {
        assert_eq!(
            NeoRFDownloadSource::parse("auto"),
            Some(NeoRFDownloadSource::Auto)
        );
        assert_eq!(
            NeoRFDownloadSource::parse("AUTO"),
            Some(NeoRFDownloadSource::Auto)
        );
        assert_eq!(
            NeoRFDownloadSource::parse("hkmirror"),
            Some(NeoRFDownloadSource::Hkmirror)
        );
        assert_eq!(NeoRFDownloadSource::parse("nope"), None);
    }

    #[test]
    fn log_configs_stay_on_official_even_for_mirrors() {
        let url = "https://piston-data.mojang.com/v1/objects/abc/client-1.12.xml";
        assert_eq!(mirror().rewrite(url), url);
    }

    #[test]
    fn rewrites_asset_objects() {
        let url = "https://resources.download.minecraft.net/ab/abcdef0123";
        assert_eq!(
            mirror().rewrite(url),
            "https://bmclapi2.bangbang93.com/assets/ab/abcdef0123"
        );
    }

    #[test]
    fn rewrites_libraries_to_maven() {
        let url = "https://libraries.minecraft.net/net/java/dev/jna/jna/5.13.0/jna-5.13.0.jar";
        assert_eq!(
            mirror().rewrite(url),
            "https://bmclapi2.bangbang93.com/maven/net/java/dev/jna/jna/5.13.0/jna-5.13.0.jar"
        );
    }

    #[test]
    fn rewrites_piston_meta_keeping_path() {
        let url = "https://piston-meta.mojang.com/v1/packages/abc/1.20.1.json";
        assert_eq!(
            mirror().rewrite(url),
            "https://bmclapi2.bangbang93.com/v1/packages/abc/1.20.1.json"
        );
    }

    #[test]
    fn rewrites_neoforge_and_forge() {
        assert_eq!(
            mirror().rewrite(
                "https://maven.neoforged.net/releases/net/neoforged/neoforge/21.1.77/x.jar"
            ),
            "https://bmclapi2.bangbang93.com/maven/net/neoforged/neoforge/21.1.77/x.jar"
        );
        assert_eq!(
            mirror().rewrite(
                "https://maven.minecraftforge.net/net/minecraftforge/forge/1.20.1-47.2.0/x.jar"
            ),
            "https://bmclapi2.bangbang93.com/maven/net/minecraftforge/forge/1.20.1-47.2.0/x.jar"
        );
    }

    #[test]
    fn rewrites_fabric_meta_and_maven() {
        assert_eq!(
            mirror().rewrite("https://meta.fabricmc.net/v2/versions"),
            "https://bmclapi2.bangbang93.com/fabric-meta/v2/versions"
        );
        assert_eq!(
            mirror().rewrite("https://maven.fabricmc.net/org/ow2/asm/asm/9.7.1/asm-9.7.1.jar"),
            "https://bmclapi2.bangbang93.com/maven/org/ow2/asm/asm/9.7.1/asm-9.7.1.jar"
        );
    }

    #[test]
    fn rewrite_is_idempotent() {
        let once = mirror().rewrite("https://libraries.minecraft.net/a/b.jar");
        let twice = mirror().rewrite(&once);
        assert_eq!(once, twice);
    }

    #[test]
    fn unknown_hosts_are_left_alone() {
        let url = "https://example.com/some/file.jar";
        assert_eq!(mirror().rewrite(url), url);
    }

    #[tokio::test]
    async fn explicit_source_probe_does_not_probe_other_sources() {
        // An explicit non-auto source must never pay for a benchmark/probe of
        // the others. It returns immediately (no response is reused for it).
        let http = NeoRFHttpClient::new().unwrap();
        let (source, body) =
            neorf_resolve_source_with_manifest(&http, NeoRFDownloadSource::Official).await;
        assert_eq!(source, NeoRFDownloadSource::Official);
        assert!(body.is_none());
    }

    #[tokio::test]
    async fn auto_probe_returns_a_valid_manifest_body_to_reuse() {
        // This intentionally uses the network. It checks the contract that the
        // winning automatic probe returns its already-downloaded JSON instead
        // of throwing it away and issuing a second metadata request.
        let http = NeoRFHttpClient::new().unwrap();
        let (source, body) = tokio::time::timeout(
            std::time::Duration::from_secs(35),
            neorf_resolve_source_with_manifest(&http, NeoRFDownloadSource::Auto),
        )
        .await
        .expect("probe should finish promptly by racing all candidates");
        assert_ne!(source, NeoRFDownloadSource::Auto);
        let body = body.expect("the winning probe must reuse its manifest");
        let manifest: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert!(manifest["versions"].is_array());
        assert_eq!(manifest["latest"]["release"].is_string(), true);
    }
}
