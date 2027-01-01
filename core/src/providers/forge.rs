use std::collections::HashMap;

use serde::Deserialize;

use crate::network::{self, NeoRFHttpClient};

pub const NEORF_METADATA_URL: &str =
    "https://files.minecraftforge.net/net/minecraftforge/forge/maven-metadata.json";
pub const NEORF_PROMOTIONS_URL: &str =
    "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
pub const NEORF_META_URL: &str =
    "https://files.minecraftforge.net/net/minecraftforge/forge/${build}/meta.json";
pub const NEORF_INSTALLER_URL: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge/${version}/forge-${version}-installer";
pub const NEORF_UNIVERSAL_URL: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge/${version}/forge-${version}-universal";
pub const NEORF_CLIENT_URL: &str =
    "https://maven.minecraftforge.net/net/minecraftforge/forge/${version}/forge-${version}-client";

const NEORF_FALLBACK_METADATA: &str = include_str!("../../assets/forge/maven-metadata.json");

pub type NeoRFMavenMetadata = HashMap<String, Vec<String>>;

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFPromotions {
    #[serde(default)]
    pub promos: HashMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFBuildMeta {
    #[serde(default)]
    pub classifiers: HashMap<String, HashMap<String, String>>,
}

#[derive(Debug, thiserror::Error)]
pub enum NeoRFError {
    #[error(transparent)]
    Network(#[from] network::NeoRFError),
    #[error("unexpected response from {url} (status {status})")]
    Unexpected { url: String, status: u16 },
}

#[derive(Debug, Clone)]
pub struct NeoRFForgeMeta {
    http: NeoRFHttpClient,
}

impl NeoRFForgeMeta {
    pub fn new(http: NeoRFHttpClient) -> Self {
        Self { http }
    }

    pub async fn maven_metadata(&self) -> NeoRFMavenMetadata {
        match self
            .get_json::<NeoRFMavenMetadata>(NEORF_METADATA_URL)
            .await
        {
            Ok(metadata) => metadata,
            Err(_) => serde_json::from_str(NEORF_FALLBACK_METADATA).unwrap_or_default(),
        }
    }

    pub async fn promotions(&self) -> Result<NeoRFPromotions, NeoRFError> {
        self.get_json(NEORF_PROMOTIONS_URL).await
    }

    pub async fn build_meta(&self, build: &str) -> Result<NeoRFBuildMeta, NeoRFError> {
        self.get_json(&NEORF_META_URL.replace("${build}", build))
            .await
    }

    pub fn installer_url(build: &str) -> String {
        NEORF_INSTALLER_URL.replace("${version}", build)
    }

    pub fn universal_url(build: &str) -> String {
        NEORF_UNIVERSAL_URL.replace("${version}", build)
    }

    pub fn client_url(build: &str) -> String {
        NEORF_CLIENT_URL.replace("${version}", build)
    }

    async fn get_json<T: serde::de::DeserializeOwned>(&self, url: &str) -> Result<T, NeoRFError> {
        let response = self.http.get(url, None).await?;
        if !response.is_success() {
            return Err(NeoRFError::Unexpected {
                url: url.to_owned(),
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
    fn embedded_metadata_is_valid() {
        let metadata: NeoRFMavenMetadata = serde_json::from_str(NEORF_FALLBACK_METADATA).unwrap();
        assert!(metadata.contains_key("1.12.2"));
        assert!(metadata["1.12.2"].contains(&"1.12.2-14.23.5.2860".to_owned()));
    }

    #[test]
    fn builds_urls() {
        assert_eq!(
            NeoRFForgeMeta::installer_url("1.20.1-47.2.0"),
            "https://maven.minecraftforge.net/net/minecraftforge/forge/1.20.1-47.2.0/forge-1.20.1-47.2.0-installer"
        );
    }
}
