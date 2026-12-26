use crate::network::NeoRFStatus;
use std::time::Duration;

use super::types::NeoRFServerStatusView;
use crate::brand;
use crate::neorf::runtime;

pub async fn neorf_ping_server(
    host: String,
    port: u16,
    timeout_millis: u64,
) -> Result<NeoRFServerStatusView, String> {
    if host.trim().is_empty() {
        return Err("服务器地址不能为空".to_owned());
    }
    let host = host.trim().to_owned();
    let mut status = NeoRFStatus::new(host, port);
    if timeout_millis > 0 {
        status = status.with_timeout(Duration::from_millis(timeout_millis));
    }
    let result = status.get_status().await.map_err(|e| e.to_string())?;
    Ok(result.into())
}

pub fn neorf_probe() -> String {
    format!("{} ready, {}", brand::NEORF_CORE_NAME, brand::NEORF_VERSION)
}

pub fn neorf_core_version() -> String {
    brand::NEORF_VERSION.to_owned()
}

pub fn neorf_platform_info() -> Vec<(String, String)> {
    use crate::foundation::os::{NeoRFArch, NeoRFPlatform};
    vec![
        ("platform".to_owned(), format!("{:?}", NeoRFPlatform::current())),
        ("arch".to_owned(), format!("{:?}", NeoRFArch::current())),
    ]
}

pub fn neorf_ping_server_blocking(host: String, port: u16) -> Result<NeoRFServerStatusView, String> {
    runtime::neorf_block_on(neorf_ping_server(host, port, 0))
}
