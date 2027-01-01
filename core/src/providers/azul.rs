use serde::Deserialize;

use crate::foundation::os::{NeoRFArch, NeoRFPlatform};
use crate::network::{self, NeoRFHttpClient};

pub const NEORF_PACKAGES_URL: &str = "https://api.azul.com/metadata/v1/zulu/packages/";

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFPackage {
    pub name: String,
    pub download_url: String,
    #[serde(default)]
    pub java_version: Vec<u64>,
    #[serde(default)]
    pub latest: bool,
    #[serde(default)]
    pub package_uuid: String,
    #[serde(default)]
    pub product: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFPackageDetails {
    pub download_url: String,
    pub sha256_hash: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeoRFPackageQuery {
    pub java_version: String,
    pub os: String,
    pub arch: String,
    pub archive_type: String,
    pub java_package_type: String,
}

impl NeoRFPackageQuery {
    pub fn url(&self) -> String {
        let mut url = url::Url::parse(NEORF_PACKAGES_URL).expect("static url");
        url.query_pairs_mut()
            .append_pair("java_version", &self.java_version)
            .append_pair("os", &self.os)
            .append_pair("arch", &self.arch)
            .append_pair("archive_type", &self.archive_type)
            .append_pair("java_package_type", &self.java_package_type);
        url.into()
    }
}

pub fn neorf_platform_name(platform: NeoRFPlatform) -> &'static str {
    match platform {
        NeoRFPlatform::Windows => "windows",
        NeoRFPlatform::MacOs => "macos",
        NeoRFPlatform::Linux => "linux",
    }
}

pub fn neorf_arch_name(arch: NeoRFArch) -> &'static str {
    match arch {
        NeoRFArch::X64 => "x64",
        NeoRFArch::X86 => "x32",
        NeoRFArch::Arm64 => "aarch64",
        NeoRFArch::Arm => "arm",
    }
}

#[derive(Debug, thiserror::Error)]
pub enum NeoRFError {
    #[error(transparent)]
    Network(#[from] network::NeoRFError),
    #[error("unexpected response from {url} (status {status})")]
    Unexpected { url: String, status: u16 },
}

#[derive(Debug, Clone)]
pub struct NeoRFAzulMeta {
    http: NeoRFHttpClient,
}

impl NeoRFAzulMeta {
    pub fn new(http: NeoRFHttpClient) -> Self {
        Self { http }
    }

    pub async fn packages(
        &self,
        query: &NeoRFPackageQuery,
    ) -> Result<Vec<NeoRFPackage>, NeoRFError> {
        let url = query.url();
        let response = self.http.get(&url, None).await?;
        if !response.is_success() {
            return Err(NeoRFError::Unexpected {
                url,
                status: response.status,
            });
        }
        Ok(response.json()?)
    }

    pub async fn package_details(
        &self,
        package_uuid: &str,
    ) -> Result<NeoRFPackageDetails, NeoRFError> {
        if package_uuid.is_empty()
            || !package_uuid
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return Err(NeoRFError::Unexpected {
                url: NEORF_PACKAGES_URL.to_owned(),
                status: 400,
            });
        }
        let url = format!("{}{}", NEORF_PACKAGES_URL, package_uuid);
        let response = self.http.get(&url, None).await?;
        if !response.is_success() {
            return Err(NeoRFError::Unexpected {
                url,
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
    fn builds_query_url_like_node() {
        let query = NeoRFPackageQuery {
            java_version: "17".into(),
            os: "macos".into(),
            arch: "aarch64".into(),
            archive_type: "zip".into(),
            java_package_type: "jre".into(),
        };
        assert_eq!(
            query.url(),
            "https://api.azul.com/metadata/v1/zulu/packages/?java_version=17&os=macos&arch=aarch64&archive_type=zip&java_package_type=jre"
        );
    }

    #[test]
    fn maps_platform_and_arch_names() {
        assert_eq!(neorf_platform_name(NeoRFPlatform::Windows), "windows");
        assert_eq!(neorf_platform_name(NeoRFPlatform::MacOs), "macos");
        assert_eq!(neorf_arch_name(NeoRFArch::X64), "x64");
        assert_eq!(neorf_arch_name(NeoRFArch::X86), "x32");
        assert_eq!(neorf_arch_name(NeoRFArch::Arm64), "aarch64");
        assert_eq!(neorf_arch_name(NeoRFArch::Arm), "arm");
    }

    #[test]
    fn parses_package_list() {
        let packages: Vec<NeoRFPackage> = serde_json::from_str(
            r#"[{"availability_type": "CA", "distro_version": [17, 68, 203, 0], "download_url": "https://cdn.azul.com/zulu/bin/zulu17.68.203-ca-jre17.0.20.1-macosx_aarch64.zip", "java_version": [17, 0, 20], "latest": true, "name": "zulu17.68.203-ca-jre17.0.20.1-macosx_aarch64.zip", "openjdk_build_number": 10, "package_uuid": "x", "product": "zulu"}]"#,
        )
        .unwrap();
        assert_eq!(
            packages[0].name,
            "zulu17.68.203-ca-jre17.0.20.1-macosx_aarch64.zip"
        );
        assert_eq!(packages[0].java_version, vec![17, 0, 20]);
    }
}
