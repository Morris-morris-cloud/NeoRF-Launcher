use std::collections::BTreeMap;

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use url::{Host, Url};

use crate::network::{self, NeoRFHttpClient, NeoRFRawResponse};
use crate::providers::mojang::{NeoRFCape, NeoRFSkin};

pub const NEORF_METADATA_MAX_BYTES: usize = 16 * 1024;
pub const NEORF_RESPONSE_MAX_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeoRFAuthServer {
    pub api_root: String,
    pub metadata_raw: String,
    pub server_name: String,
    pub homepage: Option<String>,
    pub register: Option<String>,
    pub non_email_login: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeoRFGameProfile {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeoRFAuthSession {
    pub access_token: String,
    pub client_token: String,
    pub selected_profile: Option<NeoRFGameProfile>,
    pub available_profiles: Vec<NeoRFGameProfile>,
    pub user_properties: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NeoRFProfileTextures {
    pub skins: Vec<NeoRFSkin>,
    pub capes: Vec<NeoRFCape>,
}

#[derive(Debug, thiserror::Error)]
pub enum NeoRFError {
    #[error(transparent)]
    Network(#[from] network::NeoRFError),
    #[error("{0}")]
    InvalidServer(String),
    #[error("认证服务器响应异常：{0}")]
    Protocol(String),
    #[error("认证服务器返回 {status}：{message}")]
    Api { status: u16, message: String },
}

#[derive(Debug, Clone)]
pub struct NeoRFAuthlibClient {
    http: NeoRFHttpClient,
}

#[derive(Debug, Deserialize)]
struct NeoRFRawProfile {
    id: String,
    name: String,
}

#[derive(Debug, Default, Deserialize)]
struct NeoRFRawUser {
    #[serde(default)]
    properties: Vec<NeoRFRawUserProperty>,
}

#[derive(Debug, Deserialize)]
struct NeoRFRawUserProperty {
    name: String,
    value: String,
}

#[derive(Debug, Default, Deserialize)]
struct NeoRFRawAuthResponse {
    #[serde(rename = "accessToken", default)]
    access_token: Option<String>,
    #[serde(rename = "clientToken", default)]
    client_token: Option<String>,
    #[serde(rename = "selectedProfile", default)]
    selected_profile: Option<NeoRFRawProfile>,
    #[serde(rename = "availableProfiles", default)]
    available_profiles: Vec<NeoRFRawProfile>,
    #[serde(default)]
    user: Option<NeoRFRawUser>,
    #[serde(default)]
    error: Option<String>,
    #[serde(rename = "errorMessage", default)]
    error_message: Option<String>,
}

#[derive(Debug, Deserialize)]
struct NeoRFRawTextures {
    #[serde(default)]
    textures: NeoRFRawTextureSet,
}

#[derive(Debug, Default, Deserialize)]
struct NeoRFRawTextureSet {
    skin: Option<NeoRFRawTexture>,
    cape: Option<NeoRFRawTexture>,
}

#[derive(Debug, Deserialize)]
struct NeoRFRawTexture {
    url: String,
    #[serde(default)]
    metadata: Option<NeoRFRawTextureMetadata>,
}

#[derive(Debug, Deserialize)]
struct NeoRFRawTextureMetadata {
    #[serde(default)]
    model: Option<String>,
}

impl NeoRFAuthlibClient {
    pub fn new() -> Result<Self, NeoRFError> {
        Ok(Self {
            http: NeoRFHttpClient::without_redirects()?,
        })
    }

    pub async fn discover_server(&self, input: &str) -> Result<NeoRFAuthServer, NeoRFError> {
        let mut current = neorf_normalize_api_root(input)?;
        for _ in 0..4 {
            let response = self
                .http
                .get_raw(&current, NEORF_METADATA_MAX_BYTES)
                .await?;
            if !response.is_success() {
                return Err(neorf_response_error(response));
            }
            if let Some(location) = response.header("x-authlib-injector-api-location") {
                let base = Url::parse(&current).map_err(|error| {
                    NeoRFError::InvalidServer(format!("认证服务器地址无效：{error}"))
                })?;
                let resolved = base.join(location.trim()).map_err(|error| {
                    NeoRFError::InvalidServer(format!("认证服务器元数据地址无效：{error}"))
                })?;
                let next = neorf_normalize_api_root(resolved.as_str())?;
                if next != current {
                    current = next;
                    continue;
                }
            }
            let raw = std::str::from_utf8(&response.body)
                .map_err(|_| NeoRFError::Protocol("认证服务器元数据不是 UTF-8 文本".to_owned()))?;
            return neorf_parse_server_metadata(raw, &current);
        }
        Err(NeoRFError::Protocol(
            "认证服务器元数据重定向次数过多".to_owned(),
        ))
    }

    pub async fn authenticate(
        &self,
        server: &NeoRFAuthServer,
        username: &str,
        password: &str,
        client_token: &str,
    ) -> Result<NeoRFAuthSession, NeoRFError> {
        let body = json!({
            "agent": { "name": "Minecraft", "version": 1 },
            "username": username,
            "password": password,
            "clientToken": client_token,
            "requestUser": true,
        });
        let response = self
            .http
            .post_json_raw(
                &neorf_endpoint(&server.api_root, "authserver/authenticate"),
                &body,
                NEORF_RESPONSE_MAX_BYTES,
            )
            .await?;
        neorf_parse_session(response, client_token)
    }

    pub async fn refresh(
        &self,
        server: &NeoRFAuthServer,
        access_token: &str,
        client_token: &str,
        selected_profile: Option<&NeoRFGameProfile>,
    ) -> Result<NeoRFAuthSession, NeoRFError> {
        let mut body = json!({
            "accessToken": access_token,
            "clientToken": client_token,
            "requestUser": true,
        });
        if let Some(profile) = selected_profile {
            body["selectedProfile"] = json!({ "id": profile.id, "name": profile.name });
        }
        let response = self
            .http
            .post_json_raw(
                &neorf_endpoint(&server.api_root, "authserver/refresh"),
                &body,
                NEORF_RESPONSE_MAX_BYTES,
            )
            .await?;
        neorf_parse_session(response, client_token)
    }

    pub async fn validate(
        &self,
        server: &NeoRFAuthServer,
        access_token: &str,
        client_token: &str,
    ) -> Result<bool, NeoRFError> {
        let body = json!({
            "accessToken": access_token,
            "clientToken": client_token,
        });
        let response = self
            .http
            .post_json_raw(
                &neorf_endpoint(&server.api_root, "authserver/validate"),
                &body,
                NEORF_RESPONSE_MAX_BYTES,
            )
            .await?;
        match response.status {
            204 => Ok(true),
            403 => Ok(false),
            status if (200..300).contains(&status) => Ok(true),
            _ => Err(neorf_response_error(response)),
        }
    }

    pub async fn invalidate(
        &self,
        server: &NeoRFAuthServer,
        access_token: &str,
        client_token: &str,
    ) -> Result<bool, NeoRFError> {
        let body = json!({
            "accessToken": access_token,
            "clientToken": client_token,
        });
        let response = self
            .http
            .post_json_raw(
                &neorf_endpoint(&server.api_root, "authserver/invalidate"),
                &body,
                NEORF_RESPONSE_MAX_BYTES,
            )
            .await?;
        if response.is_success() {
            Ok(true)
        } else if response.status == 403 {
            Ok(false)
        } else {
            Err(neorf_response_error(response))
        }
    }

    pub async fn textures(
        &self,
        server: &NeoRFAuthServer,
        uuid: &str,
    ) -> Result<NeoRFProfileTextures, NeoRFError> {
        let id = neorf_normalize_profile_id(uuid)?;
        let url = format!(
            "{}sessionserver/session/minecraft/profile/{id}",
            server.api_root
        );
        let response = self.http.get_raw(&url, NEORF_RESPONSE_MAX_BYTES).await?;
        if response.status == 404 || response.status == 204 {
            return Ok(NeoRFProfileTextures::default());
        }
        if !response.is_success() {
            return Err(neorf_response_error(response));
        }
        neorf_parse_textures(&response)
    }
}

pub fn neorf_normalize_api_root(input: &str) -> Result<String, NeoRFError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(NeoRFError::InvalidServer(
            "认证服务器地址不能为空".to_owned(),
        ));
    }
    if input
        .chars()
        .any(|character| character.is_control() || character.is_whitespace())
    {
        return Err(NeoRFError::InvalidServer(
            "认证服务器地址不能包含空白或控制字符".to_owned(),
        ));
    }
    let candidate = if input.contains("://") {
        input.to_owned()
    } else {
        format!("https://{input}")
    };
    let mut url = Url::parse(&candidate)
        .map_err(|_| NeoRFError::InvalidServer("认证服务器地址格式不正确".to_owned()))?;
    let allowed =
        url.scheme() == "https" || (url.scheme() == "http" && neorf_is_loopback_host(&url));
    if !allowed {
        return Err(NeoRFError::InvalidServer(
            "认证服务器必须使用 HTTPS，只有本机地址允许 HTTP".to_owned(),
        ));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(NeoRFError::InvalidServer(
            "认证服务器地址不能包含用户名或密码".to_owned(),
        ));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(NeoRFError::InvalidServer(
            "认证服务器地址不能包含查询参数或片段".to_owned(),
        ));
    }
    if url.host_str().is_none() {
        return Err(NeoRFError::InvalidServer(
            "认证服务器地址缺少主机名".to_owned(),
        ));
    }
    let path = url.path().trim_end_matches('/').to_owned();
    url.set_path(if path.is_empty() { "/" } else { &path });
    let mut root = url.to_string();
    if !root.ends_with('/') {
        root.push('/');
    }
    Ok(root)
}

pub fn neorf_parse_server_metadata(
    raw: &str,
    api_root: &str,
) -> Result<NeoRFAuthServer, NeoRFError> {
    if raw.len() > NEORF_METADATA_MAX_BYTES {
        return Err(NeoRFError::Protocol(format!(
            "认证服务器元数据超过 {NEORF_METADATA_MAX_BYTES} 字节限制"
        )));
    }
    let value: Value = serde_json::from_str(raw)
        .map_err(|_| NeoRFError::Protocol("认证服务器元数据不是有效 JSON".to_owned()))?;
    let root = value
        .as_object()
        .ok_or_else(|| NeoRFError::Protocol("认证服务器元数据必须是 JSON 对象".to_owned()))?;
    let meta = root.get("meta").and_then(Value::as_object);
    let fallback = Url::parse(api_root)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_else(|| "第三方认证服务器".to_owned());
    let server_name = meta
        .and_then(|meta| meta.get("serverName"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty() && name.chars().count() <= 80)
        .unwrap_or(&fallback)
        .to_owned();
    let links = meta
        .and_then(|meta| meta.get("links"))
        .and_then(Value::as_object);
    let public_link = |key: &str| {
        links
            .and_then(|links| links.get(key))
            .and_then(Value::as_str)
            .and_then(neorf_public_link)
    };
    let non_email_login = meta
        .and_then(|meta| meta.get("feature.non_email_login"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    Ok(NeoRFAuthServer {
        api_root: api_root.to_owned(),
        metadata_raw: raw.to_owned(),
        server_name,
        homepage: public_link("homepage"),
        register: public_link("register"),
        non_email_login,
    })
}

fn neorf_public_link(value: &str) -> Option<String> {
    let value = value.trim();
    if value.len() > 2048 || value.chars().any(char::is_control) {
        return None;
    }
    let url = Url::parse(value).ok()?;
    if url.scheme() != "https" && !(url.scheme() == "http" && neorf_is_loopback_host(&url)) {
        return None;
    }
    Some(value.to_owned())
}

fn neorf_is_loopback_host(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(domain)) => domain.eq_ignore_ascii_case("localhost"),
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    }
}

fn neorf_endpoint(api_root: &str, path: &str) -> String {
    format!("{api_root}{path}")
}

fn neorf_response_error(response: NeoRFRawResponse) -> NeoRFError {
    if let Ok(payload) = serde_json::from_slice::<Value>(&response.body)
        && let Some(object) = payload.as_object()
    {
        let error = object.get("error").and_then(Value::as_str);
        let message = object
            .get("errorMessage")
            .and_then(Value::as_str)
            .or_else(|| object.get("message").and_then(Value::as_str));
        if let Some(error) = error {
            return NeoRFError::Api {
                status: response.status,
                message: message
                    .filter(|message| !message.is_empty())
                    .map(|message| format!("{error}：{message}"))
                    .unwrap_or_else(|| error.to_owned()),
            };
        }
    }
    NeoRFError::Api {
        status: response.status,
        message: format!("请求失败，HTTP 状态码 {}", response.status),
    }
}

fn neorf_parse_session(
    response: NeoRFRawResponse,
    sent_client_token: &str,
) -> Result<NeoRFAuthSession, NeoRFError> {
    if !response.is_success() {
        return Err(neorf_response_error(response));
    }
    let parsed: NeoRFRawAuthResponse = serde_json::from_slice(&response.body)
        .map_err(|_| NeoRFError::Protocol("认证响应不是有效 JSON".to_owned()))?;
    if let Some(error) = parsed.error {
        return Err(NeoRFError::Api {
            status: response.status,
            message: parsed
                .error_message
                .filter(|message| !message.is_empty())
                .map(|message| format!("{error}：{message}"))
                .unwrap_or(error),
        });
    }
    let access_token = parsed
        .access_token
        .filter(|token| !token.is_empty())
        .ok_or_else(|| NeoRFError::Protocol("认证响应缺少访问令牌".to_owned()))?;
    let client_token = parsed
        .client_token
        .filter(|token| !token.is_empty())
        .unwrap_or_else(|| sent_client_token.to_owned());
    if client_token != sent_client_token {
        return Err(NeoRFError::Protocol(
            "认证响应的客户端令牌不匹配".to_owned(),
        ));
    }
    let selected_profile = parsed
        .selected_profile
        .map(neorf_parse_profile)
        .transpose()?;
    let mut available_profiles = Vec::new();
    for profile in parsed.available_profiles {
        let profile = neorf_parse_profile(profile)?;
        if !available_profiles
            .iter()
            .any(|item: &NeoRFGameProfile| item.id == profile.id)
        {
            available_profiles.push(profile);
        }
    }
    let user_properties = neorf_user_properties(parsed.user);
    Ok(NeoRFAuthSession {
        access_token,
        client_token,
        selected_profile,
        available_profiles,
        user_properties,
    })
}

fn neorf_parse_profile(profile: NeoRFRawProfile) -> Result<NeoRFGameProfile, NeoRFError> {
    let name = profile.name.trim();
    if name.is_empty() || name.chars().count() > 32 {
        return Err(NeoRFError::Protocol("角色名称无效".to_owned()));
    }
    Ok(NeoRFGameProfile {
        id: neorf_normalize_profile_id(&profile.id)?,
        name: name.to_owned(),
    })
}

fn neorf_normalize_profile_id(id: &str) -> Result<String, NeoRFError> {
    let normalized = id.trim().replace('-', "").to_ascii_lowercase();
    if normalized.len() != 32 || !normalized.chars().all(|value| value.is_ascii_hexdigit()) {
        return Err(NeoRFError::Protocol("角色 UUID 格式无效".to_owned()));
    }
    Ok(normalized)
}

fn neorf_user_properties(user: Option<NeoRFRawUser>) -> String {
    let mut properties: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for property in user.into_iter().flat_map(|user| user.properties) {
        if property.name.is_empty() {
            continue;
        }
        properties
            .entry(property.name)
            .or_default()
            .push(property.value);
    }
    serde_json::to_string(&properties).unwrap_or_else(|_| "{}".to_owned())
}

fn neorf_parse_textures(response: &NeoRFRawResponse) -> Result<NeoRFProfileTextures, NeoRFError> {
    let payload: Value = serde_json::from_slice(&response.body)
        .map_err(|_| NeoRFError::Protocol("游戏档案响应不是有效 JSON".to_owned()))?;
    let property = payload
        .get("properties")
        .and_then(Value::as_array)
        .and_then(|properties| {
            properties
                .iter()
                .find(|property| property.get("name").and_then(Value::as_str) == Some("textures"))
        })
        .and_then(|property| property.get("value"))
        .and_then(Value::as_str);
    let Some(property) = property else {
        return Ok(NeoRFProfileTextures::default());
    };
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(property)
        .map_err(|_| NeoRFError::Protocol("纹理属性不是有效 Base64".to_owned()))?;
    let textures: NeoRFRawTextures = serde_json::from_slice(&decoded)
        .map_err(|_| NeoRFError::Protocol("纹理属性不是有效 JSON".to_owned()))?;
    let mut result = NeoRFProfileTextures::default();
    if let Some(skin) = textures.textures.skin
        && neorf_safe_texture_url(&skin.url)
    {
        let variant = skin
            .metadata
            .and_then(|metadata| metadata.model)
            .map(|model| {
                if model.eq_ignore_ascii_case("slim") {
                    "SLIM"
                } else {
                    "CLASSIC"
                }
            })
            .map(str::to_owned);
        result.skins.push(NeoRFSkin {
            id: None,
            state: Some("ACTIVE".to_owned()),
            url: skin.url,
            variant,
            alias: None,
            base64: None,
        });
    }
    if let Some(cape) = textures.textures.cape
        && neorf_safe_texture_url(&cape.url)
    {
        result.capes.push(NeoRFCape {
            id: None,
            state: Some("ACTIVE".to_owned()),
            url: cape.url,
            alias: None,
            base64: None,
        });
    }
    Ok(result)
}

fn neorf_safe_texture_url(value: &str) -> bool {
    Url::parse(value).is_ok_and(|url| {
        url.scheme() == "https" || (url.scheme() == "http" && neorf_is_loopback_host(&url))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_https_server_root() {
        assert_eq!(
            neorf_normalize_api_root("littleskin.cn/api/yggdrasil").unwrap(),
            "https://littleskin.cn/api/yggdrasil/"
        );
        assert_eq!(
            neorf_normalize_api_root("https://example.com").unwrap(),
            "https://example.com/"
        );
    }

    #[test]
    fn rejects_unsafe_server_urls() {
        assert!(neorf_normalize_api_root("http://example.com").is_err());
        assert!(neorf_normalize_api_root("https://example.com/?x=1").is_err());
        assert!(neorf_normalize_api_root("https://example.com/#x").is_err());
        assert!(neorf_normalize_api_root("https://user:password@example.com").is_err());
        assert!(neorf_normalize_api_root("file:///tmp/server").is_err());
        assert!(neorf_normalize_api_root("https://example.com/a b").is_err());
        assert_eq!(
            neorf_normalize_api_root("http://127.0.0.1:8080/api").unwrap(),
            "http://127.0.0.1:8080/api/"
        );
    }

    #[test]
    fn parses_metadata_fields() {
        let raw = r#"{"meta":{"serverName":"Example Skin","links":{"homepage":"https://example.com","register":"http://example.com/register"},"feature.non_email_login":true},"skinDomains":[]}"#;
        let server = neorf_parse_server_metadata(raw, "https://example.com/").unwrap();
        assert_eq!(server.server_name, "Example Skin");
        assert_eq!(server.homepage.as_deref(), Some("https://example.com"));
        assert_eq!(server.register, None);
        assert!(server.non_email_login);
        assert_eq!(server.metadata_raw, raw);
    }

    #[test]
    fn parses_authenticate_response() {
        let body = br#"{"accessToken":"access","clientToken":"client","selectedProfile":{"id":"00112233-4455-6677-8899-aabbccddeeff","name":"Alex"},"availableProfiles":[{"id":"00112233445566778899aabbccddeeff","name":"Alex"}],"user":{"properties":[{"name":"preferredLanguage","value":"zh_CN"}]}}"#;
        let session = neorf_parse_session(
            NeoRFRawResponse {
                status: 200,
                headers: Vec::new(),
                body: body.to_vec(),
            },
            "client",
        )
        .unwrap();
        assert_eq!(session.access_token, "access");
        assert_eq!(session.client_token, "client");
        assert_eq!(
            session.selected_profile.unwrap().id,
            "00112233445566778899aabbccddeeff"
        );
        assert_eq!(session.available_profiles.len(), 1);
        assert_eq!(
            session.user_properties,
            r#"{"preferredLanguage":["zh_CN"]}"#
        );
    }

    #[test]
    fn rejects_mismatched_client_token() {
        let body = br#"{"accessToken":"access","clientToken":"other","selectedProfile":{"id":"00112233445566778899aabbccddeeff","name":"Alex"}}"#;
        let error = neorf_parse_session(
            NeoRFRawResponse {
                status: 200,
                headers: Vec::new(),
                body: body.to_vec(),
            },
            "client",
        )
        .unwrap_err();
        assert!(matches!(error, NeoRFError::Protocol(_)));
    }

    #[test]
    fn surfaces_yggdrasil_error_message() {
        let body =
            br#"{"error":"ForbiddenOperationException","errorMessage":"Invalid credentials."}"#;
        let error = neorf_parse_session(
            NeoRFRawResponse {
                status: 403,
                headers: Vec::new(),
                body: body.to_vec(),
            },
            "client",
        )
        .unwrap_err();
        assert!(error.to_string().contains("Invalid credentials."));
    }

    #[test]
    fn parses_textures_property() {
        let texture_json = r#"{"textures":{"skin":{"url":"https://example.com/skin.png","metadata":{"model":"slim"}},"cape":{"url":"https://example.com/cape.png"}}}"#;
        let encoded = base64::engine::general_purpose::STANDARD.encode(texture_json);
        let body = serde_json::to_vec(&json!({
            "id": "00112233445566778899aabbccddeeff",
            "name": "Alex",
            "properties": [{ "name": "textures", "value": encoded }]
        }))
        .unwrap();
        let textures = neorf_parse_textures(&NeoRFRawResponse {
            status: 200,
            headers: Vec::new(),
            body,
        })
        .unwrap();
        assert_eq!(textures.skins.len(), 1);
        assert_eq!(textures.skins[0].variant.as_deref(), Some("SLIM"));
        assert_eq!(textures.capes.len(), 1);
    }
}
