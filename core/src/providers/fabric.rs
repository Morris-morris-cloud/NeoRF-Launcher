use serde::Deserialize;

use crate::foundation::options::NeoRFLoaderKind;
use crate::loader::source_mapper::{NeoRFDownloadSource, NeoRFSourceMapper};
use crate::network::{self, NeoRFHttpClient};

#[derive(Debug, Clone, Copy)]
pub struct NeoRFEndpoints {
    pub metadata: &'static str,
    pub profile: &'static str,
}

pub const NEORF_FABRIC: NeoRFEndpoints = NeoRFEndpoints {
    metadata: "https://meta.fabricmc.net/v2/versions",
    profile: "https://meta.fabricmc.net/v2/versions/loader/${version}/${build}/profile/json",
};

pub const NEORF_LEGACY_FABRIC: NeoRFEndpoints = NeoRFEndpoints {
    metadata: "https://meta.legacyfabric.net/v2/versions",
    profile: "https://meta.legacyfabric.net/v2/versions/loader/${version}/${build}/profile/json",
};

pub const NEORF_QUILT: NeoRFEndpoints = NeoRFEndpoints {
    metadata: "https://meta.quiltmc.org/v3/versions",
    profile: "https://meta.quiltmc.org/v3/versions/loader/${version}/${build}/profile/json",
};

impl NeoRFEndpoints {
    pub fn for_kind(kind: NeoRFLoaderKind) -> Option<Self> {
        match kind {
            NeoRFLoaderKind::Fabric => Some(NEORF_FABRIC),
            NeoRFLoaderKind::LegacyFabric => Some(NEORF_LEGACY_FABRIC),
            NeoRFLoaderKind::Quilt => Some(NEORF_QUILT),
            NeoRFLoaderKind::Forge | NeoRFLoaderKind::NeoForge => None,
        }
    }

    pub fn profile_url(&self, version: &str, build: &str) -> String {
        self.profile
            .replacen("${build}", build, 1)
            .replacen("${version}", version, 1)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFVersionsMeta {
    #[serde(default)]
    pub game: Vec<NeoRFGameVersion>,
    #[serde(default)]
    pub loader: Vec<NeoRFLoaderVersion>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFGameVersion {
    pub version: String,
    #[serde(default)]
    pub stable: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFLoaderVersion {
    pub version: String,
    #[serde(default)]
    pub stable: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum NeoRFError {
    #[error(transparent)]
    Network(#[from] network::NeoRFError),
    #[error("unexpected response from {url} (status {status})")]
    Unexpected { url: String, status: u16 },
}

#[derive(Debug, Clone)]
pub struct NeoRFFabricMeta {
    http: NeoRFHttpClient,
    endpoints: NeoRFEndpoints,
    source: NeoRFSourceMapper,
}

impl NeoRFFabricMeta {
    pub fn new(http: NeoRFHttpClient, endpoints: NeoRFEndpoints) -> Self {
        Self {
            http,
            endpoints,
            source: NeoRFSourceMapper::new(NeoRFDownloadSource::Official),
        }
    }

    pub fn with_source(mut self, source: NeoRFDownloadSource) -> Self {
        self.source = NeoRFSourceMapper::new(source);
        self
    }

    pub fn endpoints(&self) -> NeoRFEndpoints {
        self.endpoints
    }

    pub async fn versions(&self) -> Result<NeoRFVersionsMeta, NeoRFError> {
        self.get_json(self.endpoints.metadata).await
    }

    pub async fn profile(
        &self,
        version: &str,
        build: &str,
    ) -> Result<serde_json::Value, NeoRFError> {
        self.get_json(&self.endpoints.profile_url(version, build))
            .await
    }

    async fn get_json<T: serde::de::DeserializeOwned>(&self, url: &str) -> Result<T, NeoRFError> {
        let target = self.source.rewrite(url);
        let response = self.http.get(&target, None).await?;
        if !response.is_success() {
            return Err(NeoRFError::Unexpected {
                url: target,
                status: response.status,
            });
        }
        Ok(response.json()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_profile_url() {
        assert_eq!(
            NEORF_FABRIC.profile_url("1.20.1", "0.16.9"),
            "https://meta.fabricmc.net/v2/versions/loader/1.20.1/0.16.9/profile/json"
        );
        assert_eq!(
            NEORF_QUILT.profile_url("1.20.1", "0.26.0"),
            "https://meta.quiltmc.org/v3/versions/loader/1.20.1/0.26.0/profile/json"
        );
    }
}
