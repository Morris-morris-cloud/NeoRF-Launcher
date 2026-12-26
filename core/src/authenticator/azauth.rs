use super::{
    NeoRFAccount, NeoRFAccountMeta, NeoRFAccountProfile, NeoRFAccountType, NeoRFAzAuthUserInfo,
    NeoRFError,
};
use crate::network::NeoRFHttpClient;
use crate::providers::azauth::{
    NeoRFAuthOutcome, NeoRFAzAuthClient, NeoRFSkinData, NeoRFUserData,
};
use crate::providers::mojang::NeoRFSkin;

#[derive(Debug, Clone)]
pub struct NeoRFAzAuth {
    client: NeoRFAzAuthClient,
    base_url: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NeoRFAzAuthLogin {
    NeoRFAccount(Box<NeoRFAccount>),
    TwoFactorRequired,
}

impl NeoRFAzAuth {
    pub fn new(http: NeoRFHttpClient, base_url: &str) -> Result<Self, NeoRFError> {
        Ok(Self {
            client: NeoRFAzAuthClient::new(http, base_url)?,
            base_url: base_url.trim_end_matches('/').to_owned(),
        })
    }

    pub fn client(&self) -> &NeoRFAzAuthClient {
        &self.client
    }

    pub async fn login(
        &self,
        username: &str,
        password: &str,
        code: Option<&str>,
    ) -> Result<NeoRFAzAuthLogin, NeoRFError> {
        match self.client.authenticate(username, password, code).await? {
            NeoRFAuthOutcome::TwoFactorRequired => Ok(NeoRFAzAuthLogin::TwoFactorRequired),
            NeoRFAuthOutcome::User(user) => {
                let mut account = self.account_from(user).await?;
                account.auth_server = Some(self.base_url.clone());
                Ok(NeoRFAzAuthLogin::NeoRFAccount(Box::new(account)))
            }
        }
    }

    pub async fn verify(&self, account: &NeoRFAccount) -> Result<NeoRFAccount, NeoRFError> {
        let user = self.client.verify(&account.access_token).await?;
        let mut refreshed = self.account_from(user).await?;
        refreshed.auth_server = Some(self.base_url.clone());
        Ok(refreshed)
    }

    pub async fn signout(&self, account: &NeoRFAccount) -> Result<bool, NeoRFError> {
        Ok(self.client.logout(&account.access_token).await?)
    }

    async fn account_from(&self, user: NeoRFUserData) -> Result<NeoRFAccount, NeoRFError> {
        let id = user
            .id
            .as_ref()
            .map(|id| match id {
                serde_json::Value::String(value) => value.clone(),
                other => other.to_string(),
            })
            .unwrap_or_default();
        let skin = self.client.skin(&id).await?;
        Ok(neorf_account_from(user, skin))
    }
}

pub fn neorf_account_from(user: NeoRFUserData, skin: NeoRFSkinData) -> NeoRFAccount {
    NeoRFAccount {
        account_id: NeoRFAccount::new_id(),
        access_token: user.access_token,
        client_token: user.uuid.clone(),
        uuid: user.uuid,
        name: user.username,
        refresh_token: None,
        user_properties: "{}".to_owned(),
        meta: NeoRFAccountMeta::offline(NeoRFAccountType::AzAuth, false),
        xbox_account: None,
        profile: NeoRFAccountProfile {
            skins: vec![NeoRFSkin {
                id: None,
                state: None,
                url: skin.url,
                variant: None,
                alias: None,
                base64: skin.base64,
            }],
            capes: Vec::new(),
        },
        client_id: None,
        auth_server: None,
        user_info: Some(NeoRFAzAuthUserInfo {
            id: user.id,
            banned: user.banned,
            money: user.money,
            role: user.role,
            verified: user.email_verified,
        }),
        authlib_server: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_user_data_to_account_like_node() {
        let user = NeoRFUserData {
            id: Some(serde_json::json!(12)),
            username: "NeoRF_Tester".into(),
            uuid: "9a2f".into(),
            access_token: "tok".into(),
            email_verified: Some(true),
            money: Some(42.5),
            role: Some(serde_json::json!({"name": "Admin"})),
            banned: Some(false),
        };
        let skin = NeoRFSkinData {
            url: "https://example.com/api/skin-api/skins/12".into(),
            base64: Some("data:image/png;base64,AAAA".into()),
        };
        let account = neorf_account_from(user, skin);
        assert_eq!(account.client_token, "9a2f");
        assert_eq!(account.uuid, "9a2f");
        assert_eq!(account.meta.kind, NeoRFAccountType::AzAuth);
        assert_eq!(account.meta.online, Some(false));
        let info = account.user_info.clone().unwrap();
        assert_eq!(info.verified, Some(true));
        assert_eq!(info.money, Some(42.5));
        assert_eq!(
            account.profile.skins[0].base64.as_deref(),
            Some("data:image/png;base64,AAAA")
        );

        let json = serde_json::to_value(&account).unwrap();
        assert_eq!(json["meta"]["type"], "AZauth");
        assert_eq!(json["user_info"]["banned"], false);
        assert!(json.get("refresh_token").is_none());
        assert!(json["profile"]["skins"][0].get("id").is_none());
    }
}
