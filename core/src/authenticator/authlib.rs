use super::{NeoRFAccount, NeoRFAccountMeta, NeoRFAccountProfile, NeoRFAccountType, NeoRFError};
use crate::providers::authlib::{
    NeoRFAuthServer, NeoRFAuthSession, NeoRFAuthlibClient, NeoRFGameProfile,
};

#[derive(Debug, Clone)]
pub struct NeoRFAuthlib {
    client: NeoRFAuthlibClient,
}

#[derive(Debug, Clone)]
pub struct NeoRFAuthlibPendingSession {
    pub access_token: String,
    pub client_token: String,
    pub available_profiles: Vec<NeoRFGameProfile>,
    pub user_properties: String,
}

#[derive(Debug, Clone)]
pub enum NeoRFAuthlibLoginOutcome {
    NeoRFAccount(Box<NeoRFAccount>),
    SelectProfile {
        session: NeoRFAuthlibPendingSession,
        profiles: Vec<NeoRFGameProfile>,
    },
}

impl NeoRFAuthlib {
    pub fn new() -> Result<Self, NeoRFError> {
        Ok(Self {
            client: NeoRFAuthlibClient::new()?,
        })
    }

    pub fn client(&self) -> &NeoRFAuthlibClient {
        &self.client
    }

    pub async fn discover_server(&self, input: &str) -> Result<NeoRFAuthServer, NeoRFError> {
        Ok(self.client.discover_server(input).await?)
    }

    pub async fn login(
        &self,
        server: &NeoRFAuthServer,
        username: &str,
        password: &str,
    ) -> Result<NeoRFAuthlibLoginOutcome, NeoRFError> {
        if username.trim().is_empty() {
            return Err(NeoRFError::InvalidInput("请输入用户名或邮箱".to_owned()));
        }
        if password.is_empty() {
            return Err(NeoRFError::InvalidInput("请输入密码".to_owned()));
        }
        let client_token = neorf_random_hex();
        let session = self
            .client
            .authenticate(server, username.trim(), password, &client_token)
            .await?;
        if let Some(profile) = session.selected_profile.clone() {
            return Ok(NeoRFAuthlibLoginOutcome::NeoRFAccount(Box::new(
                neorf_account_from(server, &session, &profile),
            )));
        }
        if session.available_profiles.is_empty() {
            return Err(NeoRFError::InvalidInput(
                "该账号没有可用角色，请先在认证服务器创建角色".to_owned(),
            ));
        }
        if session.available_profiles.len() == 1 {
            let profile = session.available_profiles[0].clone();
            let account = self
                .select_profile(server, &neorf_pending_from(&session), &profile.id)
                .await?;
            return Ok(NeoRFAuthlibLoginOutcome::NeoRFAccount(Box::new(account)));
        }
        let pending = neorf_pending_from(&session);
        let profiles = pending.available_profiles.clone();
        Ok(NeoRFAuthlibLoginOutcome::SelectProfile {
            session: pending,
            profiles,
        })
    }

    pub async fn select_profile(
        &self,
        server: &NeoRFAuthServer,
        pending: &NeoRFAuthlibPendingSession,
        profile_id: &str,
    ) -> Result<NeoRFAccount, NeoRFError> {
        let selected = pending
            .available_profiles
            .iter()
            .find(|profile| profile.id.eq_ignore_ascii_case(profile_id))
            .cloned()
            .ok_or_else(|| NeoRFError::InvalidInput("所选角色不存在，请重新登录".to_owned()))?;
        let session = self
            .client
            .refresh(
                server,
                &pending.access_token,
                &pending.client_token,
                Some(&selected),
            )
            .await?;
        let profile = session
            .selected_profile
            .clone()
            .ok_or_else(|| NeoRFError::InvalidInput("认证服务器没有返回所选角色".to_owned()))?;
        if profile.id != selected.id {
            return Err(NeoRFError::InvalidInput(
                "认证服务器返回的角色与所选角色不一致".to_owned(),
            ));
        }
        let mut merged = session;
        merged.available_profiles = pending.available_profiles.clone();
        if merged.user_properties == "{}" {
            merged.user_properties = pending.user_properties.clone();
        }
        Ok(neorf_account_from(server, &merged, &profile))
    }

    pub async fn refresh_server(
        &self,
        mut account: NeoRFAccount,
    ) -> Result<NeoRFAccount, NeoRFError> {
        let input = account
            .authlib_server
            .as_ref()
            .map(|server| server.api_root.clone())
            .or_else(|| account.auth_server.clone())
            .ok_or_else(|| NeoRFError::InvalidInput("第三方账号缺少认证服务器地址".to_owned()))?;
        let server = self.client.discover_server(&input).await?;
        account.auth_server = Some(server.api_root.clone());
        account.authlib_server = Some(server);
        Ok(account)
    }

    pub async fn refresh(&self, account: &NeoRFAccount) -> Result<NeoRFAccount, NeoRFError> {
        let server = account.authlib_server.as_ref().ok_or_else(|| {
            NeoRFError::InvalidInput("第三方账号缺少服务器元数据，请重新登录".to_owned())
        })?;
        let session = self
            .client
            .refresh(server, &account.access_token, &account.client_token, None)
            .await?;
        let profile = session
            .selected_profile
            .clone()
            .ok_or_else(|| NeoRFError::InvalidInput("认证服务器没有返回当前角色".to_owned()))?;
        if !profile.id.eq_ignore_ascii_case(&account.uuid) {
            return Err(NeoRFError::InvalidInput(
                "认证服务器返回的角色与当前账号不一致，请重新登录".to_owned(),
            ));
        }
        let mut refreshed = account.clone();
        refreshed.access_token = session.access_token;
        refreshed.client_token = session.client_token;
        refreshed.uuid = profile.id;
        refreshed.name = profile.name;
        refreshed.user_properties = session.user_properties;
        refreshed.meta.kind = NeoRFAccountType::Authlib;
        refreshed.meta.online = Some(true);
        Ok(refreshed)
    }

    pub async fn validate(&self, account: &NeoRFAccount) -> Result<bool, NeoRFError> {
        let server = account.authlib_server.as_ref().ok_or_else(|| {
            NeoRFError::InvalidInput("第三方账号缺少服务器元数据，请重新登录".to_owned())
        })?;
        Ok(self
            .client
            .validate(server, &account.access_token, &account.client_token)
            .await?)
    }

    pub async fn signout(&self, account: &NeoRFAccount) -> Result<bool, NeoRFError> {
        let server = account.authlib_server.as_ref().ok_or_else(|| {
            NeoRFError::InvalidInput("第三方账号缺少服务器元数据，请重新登录".to_owned())
        })?;
        Ok(self
            .client
            .invalidate(server, &account.access_token, &account.client_token)
            .await?)
    }

    pub async fn refresh_profile(
        &self,
        account: &NeoRFAccount,
    ) -> Result<NeoRFAccount, NeoRFError> {
        let server = account.authlib_server.as_ref().ok_or_else(|| {
            NeoRFError::InvalidInput("第三方账号缺少服务器元数据，请重新登录".to_owned())
        })?;
        let textures = self.client.textures(server, &account.uuid).await?;
        let mut refreshed = account.clone();
        refreshed.profile = NeoRFAccountProfile {
            skins: textures.skins,
            capes: textures.capes,
        };
        Ok(refreshed)
    }
}

fn neorf_pending_from(session: &NeoRFAuthSession) -> NeoRFAuthlibPendingSession {
    NeoRFAuthlibPendingSession {
        access_token: session.access_token.clone(),
        client_token: session.client_token.clone(),
        available_profiles: session.available_profiles.clone(),
        user_properties: session.user_properties.clone(),
    }
}

fn neorf_account_from(
    server: &NeoRFAuthServer,
    session: &NeoRFAuthSession,
    profile: &NeoRFGameProfile,
) -> NeoRFAccount {
    NeoRFAccount {
        account_id: NeoRFAccount::new_id(),
        access_token: session.access_token.clone(),
        client_token: session.client_token.clone(),
        uuid: profile.id.clone(),
        name: profile.name.clone(),
        refresh_token: None,
        user_properties: session.user_properties.clone(),
        meta: NeoRFAccountMeta::offline(NeoRFAccountType::Authlib, true),
        xbox_account: None,
        profile: NeoRFAccountProfile::default(),
        client_id: None,
        auth_server: Some(server.api_root.clone()),
        user_info: None,
        authlib_server: Some(server.clone()),
    }
}

fn neorf_random_hex() -> String {
    let mut bytes = [0u8; 16];
    rand::fill(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
