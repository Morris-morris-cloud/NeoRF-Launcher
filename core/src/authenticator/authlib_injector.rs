use std::path::{Path, PathBuf};

use super::NeoRFError;
use crate::foundation::hash::{neorf_sha256_bytes, neorf_sha256_file};
use crate::network::NeoRFHttpClient;

pub const NEORF_AUTHLIB_INJECTOR_VERSION: &str = "1.2.8";
pub const NEORF_AUTHLIB_INJECTOR_BUILD: u32 = 56;
pub const NEORF_AUTHLIB_INJECTOR_SHA256: &str =
    "9c7f4343e6c82034958ffb48c14a2cb0c85928be7283103ce17da00c6d5a7b10";
pub const NEORF_AUTHLIB_INJECTOR_FILENAME: &str = "authlib-injector-1.2.8.jar";
const NEORF_MAX_BYTES: usize = 16 * 1024 * 1024;

pub fn neorf_artifact_path(root: &Path) -> PathBuf {
    root.join("runtime")
        .join("authlib-injector")
        .join(NEORF_AUTHLIB_INJECTOR_FILENAME)
}

pub async fn neorf_ensure_authlib_injector(root: &Path) -> Result<PathBuf, NeoRFError> {
    let path = neorf_artifact_path(root);
    if neorf_valid_artifact(&path, NEORF_AUTHLIB_INJECTOR_SHA256) {
        return Ok(path);
    }
    let mirror = format!(
        "https://bmclapi2.bangbang93.com/mirrors/authlib-injector/artifact/{NEORF_AUTHLIB_INJECTOR_BUILD}/{NEORF_AUTHLIB_INJECTOR_FILENAME}"
    );
    let official = format!(
        "https://github.com/yushijinhun/authlib-injector/releases/download/v{NEORF_AUTHLIB_INJECTOR_VERSION}/{NEORF_AUTHLIB_INJECTOR_FILENAME}"
    );
    let http = NeoRFHttpClient::new()?;
    let mut failures = Vec::new();
    for url in [mirror, official] {
        match http.get_bytes(&url, NEORF_MAX_BYTES).await {
            Ok(response) if response.is_success() => {
                if neorf_sha256_bytes(&response.body) != NEORF_AUTHLIB_INJECTOR_SHA256 {
                    failures.push(format!("{url} 的文件校验失败"));
                    continue;
                }
                neorf_write_artifact(&path, &response.body)
                    .map_err(|message| NeoRFError::Injector(message))?;
                return Ok(path);
            }
            Ok(response) => failures.push(format!("{url} 返回 HTTP {}", response.status)),
            Err(error) => failures.push(format!("{url} 下载失败：{error}")),
        }
    }
    Err(NeoRFError::Injector(format!(
        "无法获取 authlib-injector：{}",
        failures.join("；")
    )))
}

pub fn neorf_valid_artifact(path: &Path, expected_sha256: &str) -> bool {
    neorf_sha256_file(path)
        .map(|hash| hash.eq_ignore_ascii_case(expected_sha256))
        .unwrap_or(false)
}

fn neorf_write_artifact(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("创建目录失败：{error}"))?;
    }
    let temporary = path.with_extension(format!("{}.download", std::process::id()));
    std::fs::write(&temporary, bytes).map_err(|error| format!("写入文件失败：{error}"))?;
    if path.exists() {
        std::fs::remove_file(path).map_err(|error| format!("替换旧文件失败：{error}"))?;
    }
    std::fs::rename(&temporary, path).map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        format!("保存文件失败：{error}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artifact_path_is_inside_runtime_directory() {
        let root = Path::new("game");
        assert_eq!(
            neorf_artifact_path(root),
            root.join("runtime")
                .join("authlib-injector")
                .join(NEORF_AUTHLIB_INJECTOR_FILENAME)
        );
    }

    #[test]
    fn artifact_verification_requires_exact_hash() {
        let path = std::env::temp_dir().join(format!(
            "neorf-authlib-injector-test-{}.jar",
            std::process::id()
        ));
        std::fs::write(&path, b"abc").unwrap();
        let expected = neorf_sha256_bytes(b"abc");
        assert!(neorf_valid_artifact(&path, &expected));
        assert!(!neorf_valid_artifact(&path, "0000"));
        let _ = std::fs::remove_file(path);
    }
}
