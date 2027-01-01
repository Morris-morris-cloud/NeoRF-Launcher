use serde::Deserialize;
use serde_json::json;

use crate::network::{self, NeoRFHttpClient, NeoRFResponse};

pub const NEORF_USER_AUTHENTICATE_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
pub const NEORF_XSTS_AUTHORIZE_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
pub const NEORF_MINECRAFT_RELYING_PARTY: &str = "rp://api.minecraftservices.com/";
pub const NEORF_XBOXLIVE_RELYING_PARTY: &str = "http://xboxlive.com";

#[derive(Debug, Clone)]
pub struct NeoRFXboxLive {
    http: NeoRFHttpClient,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct NeoRFXboxToken {
    pub issue_instant: String,
    pub not_after: String,
    pub token: String,
    pub display_claims: NeoRFDisplayClaims,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFDisplayClaims {
    #[serde(default)]
    pub xui: Vec<NeoRFXuiClaim>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoRFXuiClaim {
    pub uhs: String,
    #[serde(default)]
    pub xid: Option<String>,
    #[serde(default)]
    pub gtg: Option<String>,
    #[serde(default)]
    pub agg: Option<String>,
}

impl NeoRFXboxToken {
    pub fn user_hash(&self) -> Option<&str> {
        self.display_claims
            .xui
            .first()
            .map(|claim| claim.uhs.as_str())
    }
}

#[derive(Debug, Clone, Deserialize, thiserror::Error)]
#[error("xsts error {xerr} ({}): {message}", self.kind().describe())]
pub struct NeoRFXstsError {
    #[serde(rename = "XErr")]
    pub xerr: u64,
    #[serde(rename = "Message", default)]
    pub message: String,
    #[serde(rename = "Redirect", default)]
    pub redirect: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeoRFXstsErrorKind {
    Banned,
    NoXboxAccount,
    RegionUnavailable,
    AdultVerificationRequired,
    ChildAccount,
    Unknown,
}

impl NeoRFXstsError {
    pub fn kind(&self) -> NeoRFXstsErrorKind {
        match self.xerr {
            2148916227 => NeoRFXstsErrorKind::Banned,
            2148916233 => NeoRFXstsErrorKind::NoXboxAccount,
            2148916235 => NeoRFXstsErrorKind::RegionUnavailable,
            2148916236 | 2148916237 => NeoRFXstsErrorKind::AdultVerificationRequired,
            2148916238 => NeoRFXstsErrorKind::ChildAccount,
            _ => NeoRFXstsErrorKind::Unknown,
        }
    }
}

impl NeoRFXstsErrorKind {
    pub fn describe(self) -> &'static str {
        match self {
            Self::Banned => "account banned from Xbox",
            Self::NoXboxAccount => "no Xbox account, sign up on minecraft.net first",
            Self::RegionUnavailable => "Xbox Live is unavailable in this region",
            Self::AdultVerificationRequired => "adult verification required",
            Self::ChildAccount => "child account must be added to a family",
            Self::Unknown => "unknown error",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum NeoRFError {
    #[error(transparent)]
    Network(#[from] network::NeoRFError),
    #[error(transparent)]
    Xsts(#[from] NeoRFXstsError),
    #[error("unexpected response from xbox live (status {status}): {body}")]
    Unexpected { status: u16, body: String },
}

impl NeoRFXboxLive {
    pub fn new(http: NeoRFHttpClient) -> Self {
        Self { http }
    }

    pub async fn authenticate(
        &self,
        microsoft_access_token: &str,
    ) -> Result<NeoRFXboxToken, NeoRFError> {
        let body = json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={microsoft_access_token}"),
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT",
        });
        let response = self
            .http
            .post_json(NEORF_USER_AUTHENTICATE_URL, &body, None)
            .await?;
        Self::parse(response)
    }

    pub async fn authorize(
        &self,
        xbl_token: &str,
        relying_party: &str,
    ) -> Result<NeoRFXboxToken, NeoRFError> {
        let body = json!({
            "Properties": {
                "SandboxId": "RETAIL",
                "UserTokens": [xbl_token],
            },
            "RelyingParty": relying_party,
            "TokenType": "JWT",
        });
        let response = self
            .http
            .post_json(NEORF_XSTS_AUTHORIZE_URL, &body, None)
            .await?;
        Self::parse(response)
    }

    pub async fn authorize_minecraft(&self, xbl_token: &str) -> Result<NeoRFXboxToken, NeoRFError> {
        self.authorize(xbl_token, NEORF_MINECRAFT_RELYING_PARTY)
            .await
    }

    pub async fn authorize_xboxlive(&self, xbl_token: &str) -> Result<NeoRFXboxToken, NeoRFError> {
        self.authorize(xbl_token, NEORF_XBOXLIVE_RELYING_PARTY)
            .await
    }

    fn parse(response: NeoRFResponse) -> Result<NeoRFXboxToken, NeoRFError> {
        if response.is_success() {
            return Ok(response.json()?);
        }
        match response.json::<NeoRFXstsError>() {
            Ok(error) => Err(NeoRFError::Xsts(error)),
            Err(_) => Err(NeoRFError::Unexpected {
                status: response.status,
                body: response.body,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_token_response() {
        let response = NeoRFResponse {
            status: 200,
            body: r#"{
                "IssueInstant": "2020-12-07T19:52:08.4463796Z",
                "NotAfter": "2020-12-21T19:52:08.4463796Z",
                "Token": "token",
                "DisplayClaims": { "xui": [{ "uhs": "userhash" }] }
            }"#
            .into(),
        };
        let token = NeoRFXboxLive::parse(response).unwrap();
        assert_eq!(token.token, "token");
        assert_eq!(token.user_hash(), Some("userhash"));
    }

    #[test]
    fn parses_xsts_error() {
        let response = NeoRFResponse {
            status: 401,
            body: r#"{"Identity":"0","XErr":2148916238,"Message":"","Redirect":"https://start.ui.xboxlive.com/AddChildToFamily"}"#.into(),
        };
        match NeoRFXboxLive::parse(response) {
            Err(NeoRFError::Xsts(error)) => {
                assert_eq!(error.kind(), NeoRFXstsErrorKind::ChildAccount);
                assert!(error.redirect.is_some());
            }
            other => panic!("unexpected result: {other:?}"),
        }
    }

    #[test]
    fn maps_known_xerr_codes() {
        let kind = |xerr| {
            NeoRFXstsError {
                xerr,
                message: String::new(),
                redirect: None,
            }
            .kind()
        };
        assert_eq!(kind(2148916227), NeoRFXstsErrorKind::Banned);
        assert_eq!(kind(2148916233), NeoRFXstsErrorKind::NoXboxAccount);
        assert_eq!(kind(2148916235), NeoRFXstsErrorKind::RegionUnavailable);
        assert_eq!(
            kind(2148916236),
            NeoRFXstsErrorKind::AdultVerificationRequired
        );
        assert_eq!(
            kind(2148916237),
            NeoRFXstsErrorKind::AdultVerificationRequired
        );
        assert_eq!(kind(2148916238), NeoRFXstsErrorKind::ChildAccount);
        assert_eq!(kind(1), NeoRFXstsErrorKind::Unknown);
    }
}
