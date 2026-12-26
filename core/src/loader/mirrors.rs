use std::time::Duration;

use crate::network::NeoRFHttpClient;

pub const NEORF_MIRRORS: [&str; 5] = [
    "https://maven.minecraftforge.net",
    "https://maven.neoforged.net/releases",
    "https://maven.creeperhost.net",
    "https://libraries.minecraft.net",
    "https://repo1.maven.org/maven2",
];

pub async fn neorf_check_url(http: &NeoRFHttpClient, url: &str, timeout: Duration) -> Option<u64> {
    http.head(url, timeout).await
}

pub async fn neorf_check_mirror(
    http: &NeoRFHttpClient,
    base: &str,
    timeout: Duration,
) -> Option<(String, u64)> {
    for mirror in NEORF_MIRRORS {
        let url = format!("{mirror}/{base}");
        if let Some(size) = neorf_check_url(http, &url, timeout).await {
            return Some((url, size));
        }
    }
    None
}
