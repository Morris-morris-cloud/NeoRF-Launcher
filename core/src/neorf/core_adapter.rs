use crate::authenticator::{
    NeoRFAccount, NeoRFAccountType, NeoRFAuthenticator, NeoRFAuthlib, NeoRFAzAuth, NeoRFOwnership,
};
use crate::network::NeoRFHttpClient;
use crate::providers::microsoft::NeoRFDeviceCode;

pub fn neorf_http() -> Result<NeoRFHttpClient, String> {
    NeoRFHttpClient::new().map_err(|e| e.to_string())
}

pub fn neorf_authenticator(client_id: Option<String>) -> Result<NeoRFAuthenticator, String> {
    match client_id.filter(|id| !id.trim().is_empty()) {
        Some(id) => NeoRFAuthenticator::with_client_id(id).map_err(|e| e.to_string()),
        None => NeoRFAuthenticator::new().map_err(|e| e.to_string()),
    }
}

pub fn neorf_normalize_client_id(client_id: &Option<String>) -> Option<String> {
    client_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn neorf_validate_auth_endpoint(value: &str) -> Result<(), String> {
    let parsed = url::Url::parse(value).map_err(|_| "认证服务器地址格式不正确".to_owned())?;
    let local = matches!(parsed.host_str(), Some("localhost" | "127.0.0.1" | "::1"));
    if parsed.scheme() == "https" || (parsed.scheme() == "http" && local) {
        Ok(())
    } else {
        Err("认证服务器必须使用 HTTPS，只有本机地址允许 HTTP".to_owned())
    }
}

#[derive(Debug, Clone)]
pub struct NeoRFAccountSnapshot {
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
    pub skins: Vec<NeoRFSkinSnapshot>,
    pub capes: Vec<NeoRFCapeSnapshot>,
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

#[derive(Debug, Clone)]
pub struct NeoRFSkinSnapshot {
    pub id: Option<String>,
    pub state: Option<String>,
    pub url: String,
    pub variant: Option<String>,
    pub alias: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NeoRFCapeSnapshot {
    pub id: Option<String>,
    pub state: Option<String>,
    pub url: String,
    pub alias: Option<String>,
}

fn neorf_kind_name(kind: NeoRFAccountType) -> String {
    kind.name().to_owned()
}

fn neorf_ownership_name(ownership: NeoRFOwnership) -> String {
    match ownership {
        NeoRFOwnership::Owned => "owned",
        NeoRFOwnership::GamePass => "game_pass",
        NeoRFOwnership::Unknown => "unknown",
    }
    .to_owned()
}

fn neorf_provider_name(account: &NeoRFAccount) -> &'static str {
    match account.meta.kind {
        NeoRFAccountType::Xbox => "microsoft",
        NeoRFAccountType::AzAuth => "azauth",
        NeoRFAccountType::Authlib => "authlib",
        NeoRFAccountType::Mojang if account.meta.online == Some(true) => "authlib",
        NeoRFAccountType::Mojang => "offline",
    }
}

pub fn neorf_snapshot(account: &NeoRFAccount) -> NeoRFAccountSnapshot {
    let xbox = account.xbox_account.as_ref();
    NeoRFAccountSnapshot {
        access_token: account.access_token.clone(),
        client_token: account.client_token.clone(),
        uuid: account.uuid.clone(),
        name: account.name.clone(),
        refresh_token: account.refresh_token.clone(),
        user_properties: account.user_properties.clone(),
        kind: neorf_kind_name(account.meta.kind),
        online: account.meta.online,
        access_token_expires_in: account.meta.access_token_expires_in,
        demo: account.meta.demo,
        ownership: neorf_ownership_name(account.meta.ownership),
        entitlements: account.meta.entitlements.clone(),
        xuid: xbox.and_then(|x| x.xuid.clone()),
        gamertag: xbox.and_then(|x| x.gamertag.clone()),
        age_group: xbox.and_then(|x| x.age_group.clone()),
        skins: account
            .profile
            .skins
            .iter()
            .map(|skin| NeoRFSkinSnapshot {
                id: skin.id.clone(),
                state: skin.state.clone(),
                url: skin.url.clone(),
                variant: skin.variant.clone(),
                alias: skin.alias.clone(),
            })
            .collect(),
        capes: account
            .profile
            .capes
            .iter()
            .map(|cape| NeoRFCapeSnapshot {
                id: cape.id.clone(),
                state: cape.state.clone(),
                url: cape.url.clone(),
                alias: cape.alias.clone(),
            })
            .collect(),
        client_id: account.client_id.clone(),
        az_user_id: account.user_info.as_ref().and_then(|info| {
            info.id.as_ref().map(|value| match value {
                serde_json::Value::String(text) => text.clone(),
                other => other.to_string(),
            })
        }),
        az_banned: account.user_info.as_ref().and_then(|info| info.banned),
        az_money: account.user_info.as_ref().and_then(|info| info.money),
        az_verified: account.user_info.as_ref().and_then(|info| info.verified),
        json: serde_json::to_string(account).unwrap_or_default(),
        account_id: account.account_id.clone(),
        provider: neorf_provider_name(account).to_owned(),
        server_name: account
            .authlib_server
            .as_ref()
            .map(|server| server.server_name.clone()),
        server_url: account
            .authlib_server
            .as_ref()
            .map(|server| server.api_root.clone())
            .or_else(|| account.auth_server.clone()),
    }
}

pub fn neorf_parse_account(json: &str) -> Result<NeoRFAccount, String> {
    serde_json::from_str(json).map_err(|e| format!("账号解析失败: {e}"))
}

pub fn neorf_snapshot_device_code(code: &NeoRFDeviceCode) -> String {
    serde_json::json!({
        "device_code": code.device_code,
        "user_code": code.user_code,
        "verification_uri": code.verification_uri,
        "expires_in": code.expires_in,
        "interval": code.interval,
        "message": code.message,
        "verification_uri_complete": code.verification_uri_complete,
    })
    .to_string()
}

pub fn neorf_parse_device_code(json: &str) -> Result<NeoRFDeviceCode, String> {
    serde_json::from_str(json).map_err(|e| format!("设备码解析失败: {e}"))
}

pub fn neorf_authlib() -> Result<NeoRFAuthlib, String> {
    NeoRFAuthlib::new().map_err(|error| error.to_string())
}

pub fn neorf_azauth(base_url: &str) -> Result<NeoRFAzAuth, String> {
    neorf_validate_auth_endpoint(base_url.trim())?;
    let http = neorf_http()?;
    NeoRFAzAuth::new(http, base_url.trim()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_servers_require_tls_except_for_loopback() {
        assert!(neorf_validate_auth_endpoint("https://auth.example.com/").is_ok());
        assert!(neorf_validate_auth_endpoint("http://127.0.0.1:8080/").is_ok());
        assert!(neorf_validate_auth_endpoint("http://auth.example.com/").is_err());
        assert!(neorf_validate_auth_endpoint("file:///tmp/auth").is_err());
    }

    #[test]
    fn client_id_normalization_ignores_blank_values() {
        assert_eq!(
            neorf_normalize_client_id(&Some("  id  ".to_owned())).as_deref(),
            Some("id")
        );
        assert_eq!(neorf_normalize_client_id(&Some("   ".to_owned())), None);
        assert_eq!(neorf_normalize_client_id(&None), None);
    }
}
