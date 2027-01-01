use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::NeoRFError;
use crate::foundation::time;
use crate::network::NeoRFHttpClient;
use crate::providers::microsoft::{
    NeoRFDeviceCode, NeoRFDeviceCodePoll, NeoRFMicrosoftOAuth, NeoRFTokenResponse,
};
use crate::providers::xbox::NeoRFXboxLive;

const NEORF_SLOW_DOWN_STEP_SECS: u64 = 5;

#[derive(Debug, Clone)]
pub struct NeoRFMicrosoftAuthenticator {
    oauth: NeoRFMicrosoftOAuth,
    xbox: NeoRFXboxLive,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeoRFMicrosoftSession {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeoRFXboxSession {
    pub user_hash: String,
    pub xbl_token: String,
    pub xsts_token: String,
    pub not_after: String,
    pub xuid: Option<String>,
    pub gamertag: Option<String>,
    pub age_group: Option<String>,
}

impl NeoRFMicrosoftAuthenticator {
    pub fn new(http: NeoRFHttpClient, oauth: NeoRFMicrosoftOAuth) -> Self {
        Self {
            oauth,
            xbox: NeoRFXboxLive::new(http),
        }
    }

    pub fn oauth(&self) -> &NeoRFMicrosoftOAuth {
        &self.oauth
    }

    pub fn xbox(&self) -> &NeoRFXboxLive {
        &self.xbox
    }

    pub async fn request_device_code(&self) -> Result<NeoRFDeviceCode, NeoRFError> {
        Ok(self.oauth.request_device_code().await?)
    }

    pub async fn wait_device_code(
        &self,
        code: &NeoRFDeviceCode,
    ) -> Result<NeoRFMicrosoftSession, NeoRFError> {
        let deadline = time::neorf_expires_at(code.expires_in);
        let mut interval = code.interval.max(1);
        loop {
            tokio::time::sleep(Duration::from_secs(interval)).await;
            match self.oauth.poll_device_code(&code.device_code).await? {
                NeoRFDeviceCodePoll::Pending => {}
                NeoRFDeviceCodePoll::SlowDown => interval += NEORF_SLOW_DOWN_STEP_SECS,
                NeoRFDeviceCodePoll::Declined => return Err(NeoRFError::DeviceCodeDeclined),
                NeoRFDeviceCodePoll::Expired => return Err(NeoRFError::DeviceCodeExpired),
                NeoRFDeviceCodePoll::Authorized(token) => return Ok(Self::session(token)),
            }
            if time::neorf_is_expired(deadline, 0) {
                return Err(NeoRFError::DeviceCodeExpired);
            }
        }
    }

    pub async fn exchange_code(
        &self,
        code: &str,
        redirect_uri: &str,
        code_verifier: Option<&str>,
    ) -> Result<NeoRFMicrosoftSession, NeoRFError> {
        let token = self
            .oauth
            .exchange_code(code, redirect_uri, code_verifier)
            .await?;
        Ok(Self::session(token))
    }

    pub async fn refresh(&self, refresh_token: &str) -> Result<NeoRFMicrosoftSession, NeoRFError> {
        let mut token = self.oauth.refresh_token(refresh_token).await?;
        if token.refresh_token.is_none() {
            token.refresh_token = Some(refresh_token.to_owned());
        }
        Ok(Self::session(token))
    }

    pub async fn xbox_session(
        &self,
        microsoft_access_token: &str,
    ) -> Result<NeoRFXboxSession, NeoRFError> {
        let xbl = self.xbox.authenticate(microsoft_access_token).await?;
        let xsts = self.xbox.authorize_minecraft(&xbl.token).await?;
        let user_hash = xbl
            .user_hash()
            .ok_or(NeoRFError::MissingUserHash)?
            .to_owned();
        let xsts_user_hash = xsts.user_hash().ok_or(NeoRFError::MissingUserHash)?;
        if xsts_user_hash != user_hash {
            return Err(NeoRFError::XboxUserHashMismatch);
        }
        let claim = xsts.display_claims.xui.first();
        Ok(NeoRFXboxSession {
            user_hash,
            xbl_token: xbl.token,
            xsts_token: xsts.token,
            not_after: xsts.not_after,
            xuid: claim.and_then(|c| c.xid.clone()),
            gamertag: claim.and_then(|c| c.gtg.clone()),
            age_group: claim.and_then(|c| c.agg.clone()),
        })
    }

    fn session(token: NeoRFTokenResponse) -> NeoRFMicrosoftSession {
        NeoRFMicrosoftSession {
            access_token: token.access_token,
            refresh_token: token.refresh_token,
            expires_at: time::neorf_expires_at(token.expires_in),
        }
    }
}
