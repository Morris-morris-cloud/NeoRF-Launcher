mod account;
pub mod authlib;
pub mod authlib_injector;
pub mod azauth;
mod error;
pub mod microsoft;
pub mod mojang;
pub mod yggdrasil;

use url::Url;

use crate::foundation::pkce::{NeoRFPkceChallenge, neorf_random_state};
use crate::foundation::time;
use crate::network::NeoRFHttpClient;
use crate::providers::microsoft::{NeoRFDeviceCode, NeoRFMicrosoftOAuth};

pub use account::{
    NeoRFAccount, NeoRFAccountMeta, NeoRFAccountProfile, NeoRFAccountType, NeoRFAzAuthUserInfo,
    NeoRFOwnership, NeoRFXboxAccount,
};
pub use authlib::{NeoRFAuthlib, NeoRFAuthlibLoginOutcome, NeoRFAuthlibPendingSession};
pub use azauth::{NeoRFAzAuth, NeoRFAzAuthLogin};
pub use error::NeoRFError;
pub use microsoft::{NeoRFMicrosoftAuthenticator, NeoRFMicrosoftSession, NeoRFXboxSession};
pub use mojang::{NeoRFMinecraftSession, NeoRFMojangAuthenticator};
pub use yggdrasil::NeoRFYggdrasil;

const NEORF_REFRESH_MARGIN_MILLIS: u64 = 2 * 60 * 60 * 1000;

#[derive(Debug, Clone)]
pub struct NeoRFAuthenticator {
    microsoft: NeoRFMicrosoftAuthenticator,
    mojang: NeoRFMojangAuthenticator,
}

#[derive(Debug, Clone)]
pub struct NeoRFAuthorizeRequest {
    pub url: String,
    pub state: String,
    pub redirect_uri: String,
    pub code_verifier: Option<String>,
}

#[derive(Debug)]
pub struct NeoRFDeviceCodeFlow<'a> {
    authenticator: &'a NeoRFAuthenticator,
    code: NeoRFDeviceCode,
}

impl NeoRFAuthenticator {
    pub fn new() -> Result<Self, NeoRFError> {
        let http = NeoRFHttpClient::new()?;
        Ok(Self::with_oauth(
            http.clone(),
            NeoRFMicrosoftOAuth::official(http),
        ))
    }

    pub fn with_client_id(client_id: impl Into<String>) -> Result<Self, NeoRFError> {
        let http = NeoRFHttpClient::new()?;
        Ok(Self::with_oauth(
            http.clone(),
            NeoRFMicrosoftOAuth::azure(http, client_id),
        ))
    }

    pub fn with_oauth(http: NeoRFHttpClient, oauth: NeoRFMicrosoftOAuth) -> Self {
        Self {
            microsoft: NeoRFMicrosoftAuthenticator::new(http.clone(), oauth),
            mojang: NeoRFMojangAuthenticator::new(http),
        }
    }

    pub fn microsoft(&self) -> &NeoRFMicrosoftAuthenticator {
        &self.microsoft
    }

    pub fn mojang(&self) -> &NeoRFMojangAuthenticator {
        &self.mojang
    }

    pub async fn device_code(&self) -> Result<NeoRFDeviceCodeFlow<'_>, NeoRFError> {
        let code = self.microsoft.request_device_code().await?;
        Ok(NeoRFDeviceCodeFlow {
            authenticator: self,
            code,
        })
    }

    pub fn authorize_request(&self) -> NeoRFAuthorizeRequest {
        let redirect_uri = self.microsoft.oauth().authority().default_redirect_uri();
        self.authorize_request_with_redirect(redirect_uri)
    }

    pub fn authorize_request_with_redirect(
        &self,
        redirect_uri: impl Into<String>,
    ) -> NeoRFAuthorizeRequest {
        let oauth = self.microsoft.oauth();
        let redirect_uri = redirect_uri.into();
        let pkce = oauth
            .authority()
            .supports_pkce()
            .then(NeoRFPkceChallenge::generate);
        let state = neorf_random_state();
        let url = oauth.authorize_url(&redirect_uri, pkce.as_ref(), &state);
        NeoRFAuthorizeRequest {
            url,
            state,
            redirect_uri,
            code_verifier: pkce.map(|p| p.verifier().to_owned()),
        }
    }

    pub async fn login_with_code(
        &self,
        code: &str,
        redirect_uri: &str,
        code_verifier: Option<&str>,
    ) -> Result<NeoRFAccount, NeoRFError> {
        let session = self
            .microsoft
            .exchange_code(code, redirect_uri, code_verifier)
            .await?;
        self.complete(session).await
    }

    pub async fn refresh(&self, account: &NeoRFAccount) -> Result<NeoRFAccount, NeoRFError> {
        let token_is_fresh = account
            .meta
            .access_token_expires_in
            .is_some_and(|expires_at| {
                time::neorf_unix_now_millis()
                    < expires_at.saturating_sub(NEORF_REFRESH_MARGIN_MILLIS)
            });
        if token_is_fresh {
            match self.refresh_profile(account).await {
                Ok(profile) => return Ok(profile),
                Err(NeoRFError::Minecraft(super::providers::mojang::NeoRFError::Api(
                    ref error,
                ))) if error.status == 401 || error.status == 403 => {}
                Err(error) => return Err(error),
            }
        }
        let refresh_token = account
            .refresh_token
            .as_deref()
            .filter(|token| !token.is_empty())
            .ok_or(NeoRFError::MissingRefreshToken)?;
        let session = self.microsoft.refresh(refresh_token).await?;
        self.complete(session).await
    }

    pub async fn full_refresh(&self, account: &NeoRFAccount) -> Result<NeoRFAccount, NeoRFError> {
        let refresh_token = account
            .refresh_token
            .as_deref()
            .filter(|token| !token.is_empty())
            .ok_or(NeoRFError::MissingRefreshToken)?;
        let session = self.microsoft.refresh(refresh_token).await?;
        self.complete(session).await
    }

    pub async fn refresh_profile(
        &self,
        account: &NeoRFAccount,
    ) -> Result<NeoRFAccount, NeoRFError> {
        let profile = self
            .mojang
            .services()
            .profile(&account.access_token)
            .await?;
        if !profile.id.eq_ignore_ascii_case(&account.uuid) {
            return Err(NeoRFError::MinecraftProfileMismatch);
        }
        let mut updated = account.clone();
        updated.uuid = profile.id;
        updated.name = profile.name;
        updated.profile = NeoRFAccountProfile {
            skins: profile.skins,
            capes: profile.capes,
        };
        Ok(updated)
    }

    pub async fn complete(
        &self,
        session: NeoRFMicrosoftSession,
    ) -> Result<NeoRFAccount, NeoRFError> {
        let refresh_token = session
            .refresh_token
            .clone()
            .ok_or(NeoRFError::MissingRefreshToken)?;
        let xbox = self.microsoft.xbox_session(&session.access_token).await?;
        let minecraft = self.mojang.login(&xbox).await?;
        self.mojang
            .resolve_account(&minecraft, &xbox, refresh_token)
            .await
    }
}

impl NeoRFAuthorizeRequest {
    pub fn extract_code(&self, redirect_url: &str) -> Result<String, NeoRFError> {
        let url = Url::parse(redirect_url.trim()).map_err(|_| NeoRFError::InvalidRedirectUrl)?;
        let mut code = None;
        let mut state = None;
        let mut error = None;
        let mut description = None;
        for (key, value) in url.query_pairs() {
            match key.as_ref() {
                "code" => code = Some(value.into_owned()),
                "state" => state = Some(value.into_owned()),
                "error" => error = Some(value.into_owned()),
                "error_description" => description = Some(value.into_owned()),
                _ => {}
            }
        }
        if let Some(error) = error {
            return Err(NeoRFError::AuthorizationDenied { error, description });
        }
        if state.as_deref() != Some(self.state.as_str()) {
            return Err(NeoRFError::StateMismatch);
        }
        code.ok_or(NeoRFError::InvalidRedirectUrl)
    }

    pub async fn login(
        &self,
        auth: &NeoRFAuthenticator,
        redirect_url: &str,
    ) -> Result<NeoRFAccount, NeoRFError> {
        let code = self.extract_code(redirect_url)?;
        auth.login_with_code(&code, &self.redirect_uri, self.code_verifier.as_deref())
            .await
    }
}

impl NeoRFDeviceCodeFlow<'_> {
    pub fn user_code(&self) -> &str {
        &self.code.user_code
    }

    pub fn verification_uri(&self) -> &str {
        &self.code.verification_uri
    }

    pub fn verification_uri_complete(&self) -> String {
        self.code.verification_uri_complete()
    }

    pub fn message(&self) -> &str {
        &self.code.message
    }

    pub fn expires_in(&self) -> u64 {
        self.code.expires_in
    }

    pub fn device_code(&self) -> &NeoRFDeviceCode {
        &self.code
    }

    pub async fn wait(self) -> Result<NeoRFAccount, NeoRFError> {
        let session = self
            .authenticator
            .microsoft
            .wait_device_code(&self.code)
            .await?;
        self.authenticator.complete(session).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(state: &str) -> NeoRFAuthorizeRequest {
        NeoRFAuthorizeRequest {
            url: String::new(),
            state: state.to_owned(),
            redirect_uri: "https://login.live.com/oauth20_desktop.srf".to_owned(),
            code_verifier: None,
        }
    }

    #[test]
    fn extracts_code_when_state_matches() {
        let code = request("abc")
            .extract_code(
                "https://login.live.com/oauth20_desktop.srf?code=M.C1_BAY&state=abc&lc=1036",
            )
            .unwrap();
        assert_eq!(code, "M.C1_BAY");
    }

    #[test]
    fn rejects_state_mismatch() {
        let result = request("abc").extract_code("https://x/?code=1&state=other");
        assert!(matches!(result, Err(NeoRFError::StateMismatch)));
    }

    #[test]
    fn surfaces_denied_authorization() {
        let result = request("abc")
            .extract_code("https://x/?error=access_denied&error_description=cancelled&state=abc");
        match result {
            Err(NeoRFError::AuthorizationDenied { error, description }) => {
                assert_eq!(error, "access_denied");
                assert_eq!(description.as_deref(), Some("cancelled"));
            }
            other => panic!("unexpected result: {other:?}"),
        }
    }

    #[test]
    fn rejects_garbage() {
        assert!(matches!(
            request("abc").extract_code("not a url"),
            Err(NeoRFError::InvalidRedirectUrl)
        ));
    }
}
