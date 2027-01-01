use super::{NeoRFAccount, NeoRFAccountMeta, NeoRFAccountProfile, NeoRFAccountType, NeoRFError};
use crate::network::NeoRFHttpClient;
use crate::providers::yggdrasil::{NeoRFSession, NeoRFYggdrasilClient};

#[derive(Debug, Clone)]
pub struct NeoRFYggdrasil {
    client: NeoRFYggdrasilClient,
}

impl NeoRFYggdrasil {
    pub fn new(http: NeoRFHttpClient) -> Self {
        Self {
            client: NeoRFYggdrasilClient::new(http),
        }
    }

    pub fn with_api(http: NeoRFHttpClient, api_url: impl Into<String>) -> Self {
        Self {
            client: NeoRFYggdrasilClient::with_api(http, api_url),
        }
    }

    pub fn client(&self) -> &NeoRFYggdrasilClient {
        &self.client
    }

    pub fn offline(username: &str) -> NeoRFAccount {
        let id = neorf_offline_uuid(username);
        NeoRFAccount {
            account_id: format!("offline:{id}"),
            access_token: id.clone(),
            client_token: id.clone(),
            uuid: id,
            name: username.to_owned(),
            refresh_token: None,
            user_properties: "{}".to_owned(),
            meta: NeoRFAccountMeta::offline(NeoRFAccountType::Mojang, false),
            xbox_account: None,
            profile: NeoRFAccountProfile::default(),
            client_id: None,
            auth_server: None,
            user_info: None,
            authlib_server: None,
        }
    }

    pub async fn login(
        &self,
        username: &str,
        password: Option<&str>,
    ) -> Result<NeoRFAccount, NeoRFError> {
        let password = password.filter(|value| !value.is_empty()).ok_or_else(|| {
            NeoRFError::InvalidInput("请输入密码；离线登录请选择离线账号".to_owned())
        })?;
        let client_token = neorf_random_hex();
        let session = self
            .client
            .authenticate(username, password, &client_token)
            .await?;
        Ok(neorf_with_server(
            neorf_account_from(session),
            self.client.api_url(),
        ))
    }

    pub async fn refresh(&self, account: &NeoRFAccount) -> Result<NeoRFAccount, NeoRFError> {
        let session = self
            .client
            .refresh(&account.access_token, &account.client_token)
            .await?;
        Ok(neorf_with_server(
            neorf_account_from(session),
            self.client.api_url(),
        ))
    }

    pub async fn validate(&self, account: &NeoRFAccount) -> Result<bool, NeoRFError> {
        Ok(self
            .client
            .validate(&account.access_token, &account.client_token)
            .await?)
    }

    pub async fn signout(&self, account: &NeoRFAccount) -> Result<bool, NeoRFError> {
        Ok(self
            .client
            .invalidate(&account.access_token, &account.client_token)
            .await?)
    }
}

fn neorf_account_from(session: NeoRFSession) -> NeoRFAccount {
    NeoRFAccount {
        account_id: NeoRFAccount::new_id(),
        access_token: session.access_token,
        client_token: session.client_token,
        uuid: session.uuid,
        name: session.name,
        refresh_token: None,
        user_properties: "{}".to_owned(),
        meta: NeoRFAccountMeta::offline(NeoRFAccountType::Mojang, true),
        xbox_account: None,
        profile: NeoRFAccountProfile::default(),
        client_id: None,
        auth_server: None,
        user_info: None,
        authlib_server: None,
    }
}

fn neorf_with_server(mut account: NeoRFAccount, api_url: &str) -> NeoRFAccount {
    account.auth_server = Some(api_url.to_owned());
    account
}

fn neorf_random_hex() -> String {
    let mut bytes = [0u8; 16];
    rand::fill(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn neorf_offline_uuid(username: &str) -> String {
    use md5::{Digest, Md5};

    let mut hash = Md5::digest(format!("OfflinePlayer:{username}").as_bytes());
    hash[6] = (hash[6] & 0x0f) | 0x30;
    hash[8] = (hash[8] & 0x3f) | 0x80;
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_account_matches_node_shape() {
        let account = NeoRFYggdrasil::offline("Steve");
        assert_eq!(account.uuid, "5627dd98e6be3c21b8a8e92344183641");
        assert_eq!(account.name, "Steve");
        assert_eq!(account.uuid.len(), 32);
        assert!(account.uuid.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(account.access_token, account.uuid);
        assert_eq!(account.client_token, account.uuid);
        assert_eq!(account.meta.kind, NeoRFAccountType::Mojang);
        assert_eq!(account.meta.online, Some(false));
        assert!(!account.is_expired());

        let json = serde_json::to_value(&account).unwrap();
        assert_eq!(json["meta"]["type"], "Mojang");
        assert_eq!(json["meta"]["online"], false);
        assert!(json.get("refresh_token").is_none());
        assert!(json.get("xboxAccount").is_none());
        assert_eq!(json["user_properties"], "{}");
        assert_eq!(NeoRFYggdrasil::offline("Steve").uuid, account.uuid);
        assert_eq!(
            NeoRFYggdrasil::offline("Steve").account_id,
            account.account_id
        );
    }

    #[test]
    fn online_session_maps_to_account() {
        let account = neorf_with_server(
            neorf_account_from(NeoRFSession {
                access_token: "a".into(),
                client_token: "c".into(),
                uuid: "id".into(),
                name: "Alex".into(),
            }),
            "https://auth.example.com",
        );
        assert_eq!(account.meta.online, Some(true));
        assert_eq!(account.meta.kind, NeoRFAccountType::Mojang);
        assert_eq!(account.uuid, "id");
        assert_eq!(
            account.auth_server.as_deref(),
            Some("https://auth.example.com")
        );
    }

    #[tokio::test]
    async fn passwordless_yggdrasil_login_does_not_silently_create_an_offline_account() {
        let client = NeoRFYggdrasil::new(NeoRFHttpClient::new().unwrap());
        let error = client.login("Steve", None).await.unwrap_err();
        assert!(error.to_string().contains("请输入密码"));
    }
}
