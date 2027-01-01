use serde::{Deserialize, Serialize};

use super::{
    NeoRFAccount, NeoRFAccountMeta, NeoRFAccountProfile, NeoRFError, NeoRFOwnership,
    NeoRFXboxAccount, NeoRFXboxSession,
};
use crate::foundation::{jwt, time};
use crate::network::NeoRFHttpClient;
use crate::providers::mojang::{
    self, NEORF_ENTITLEMENT_GAME_MINECRAFT, NEORF_ENTITLEMENT_GAME_PASS_PC,
    NEORF_ENTITLEMENT_GAME_PASS_ULTIMATE, NEORF_ENTITLEMENT_PRODUCT_MINECRAFT,
    NeoRFMinecraftServices, NeoRFProfile,
};

#[derive(Debug, Clone)]
pub struct NeoRFMojangAuthenticator {
    services: NeoRFMinecraftServices,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeoRFMinecraftSession {
    pub access_token: String,
    pub expires_in: u64,
    pub xuid: Option<String>,
}

impl NeoRFMojangAuthenticator {
    pub fn new(http: NeoRFHttpClient) -> Self {
        Self {
            services: NeoRFMinecraftServices::new(http),
        }
    }

    pub fn services(&self) -> &NeoRFMinecraftServices {
        &self.services
    }

    pub async fn login(
        &self,
        xbox: &NeoRFXboxSession,
    ) -> Result<NeoRFMinecraftSession, NeoRFError> {
        let token = self
            .services
            .login_with_xbox(&xbox.user_hash, &xbox.xsts_token)
            .await?;
        let xuid = jwt::neorf_string_claim(&token.access_token, "xuid");
        Ok(NeoRFMinecraftSession {
            access_token: token.access_token,
            expires_in: token.expires_in,
            xuid,
        })
    }

    pub async fn entitlements(&self, access_token: &str) -> Result<Vec<String>, NeoRFError> {
        let entitlements = self.services.entitlements(access_token).await?;
        Ok(entitlements.items.into_iter().map(|e| e.name).collect())
    }

    pub async fn profile(&self, access_token: &str) -> Result<Option<NeoRFProfile>, NeoRFError> {
        match self.services.profile(access_token).await {
            Ok(profile) => Ok(Some(profile)),
            Err(mojang::NeoRFError::Api(error)) if error.is_not_found() => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    pub async fn resolve_account(
        &self,
        session: &NeoRFMinecraftSession,
        xbox: &NeoRFXboxSession,
        refresh_token: String,
    ) -> Result<NeoRFAccount, NeoRFError> {
        let entitlements = self.entitlements(&session.access_token).await?;
        let ownership = neorf_ownership_from_names(&entitlements);
        if ownership == NeoRFOwnership::Unknown {
            return Err(NeoRFError::MinecraftNotOwned);
        }
        let profile = self
            .profile(&session.access_token)
            .await?
            .ok_or(NeoRFError::NoProfile { ownership })?;
        Ok(NeoRFAccount {
            account_id: NeoRFAccount::new_id(),
            access_token: session.access_token.clone(),
            client_token: profile.id.clone(),
            uuid: profile.id,
            name: profile.name,
            refresh_token: Some(refresh_token),
            user_properties: "{}".to_owned(),
            meta: NeoRFAccountMeta::xbox(
                time::neorf_expires_at_millis(session.expires_in),
                ownership,
                entitlements,
            ),
            xbox_account: Some(NeoRFXboxAccount {
                xuid: xbox.xuid.clone().or_else(|| session.xuid.clone()),
                gamertag: xbox.gamertag.clone(),
                age_group: xbox.age_group.clone(),
            }),
            profile: NeoRFAccountProfile {
                skins: profile.skins,
                capes: profile.capes,
            },
            client_id: None,
            auth_server: None,
            user_info: None,
            authlib_server: None,
        })
    }
}

pub fn neorf_ownership_from_names<S: AsRef<str>>(entitlements: &[S]) -> NeoRFOwnership {
    let has = |name: &str| entitlements.iter().any(|e| e.as_ref() == name);
    if has(NEORF_ENTITLEMENT_GAME_MINECRAFT) || has(NEORF_ENTITLEMENT_PRODUCT_MINECRAFT) {
        NeoRFOwnership::Owned
    } else if has(NEORF_ENTITLEMENT_GAME_PASS_PC) || has(NEORF_ENTITLEMENT_GAME_PASS_ULTIMATE) {
        NeoRFOwnership::GamePass
    } else {
        NeoRFOwnership::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owned_takes_precedence_over_game_pass() {
        let names = [
            "product_minecraft",
            "game_minecraft",
            "product_game_pass_pc",
        ];
        assert_eq!(neorf_ownership_from_names(&names), NeoRFOwnership::Owned);
    }

    #[test]
    fn game_pass_only() {
        assert_eq!(
            neorf_ownership_from_names(&["product_game_pass_ultimate"]),
            NeoRFOwnership::GamePass
        );
    }

    #[test]
    fn empty_is_unknown() {
        let none: [&str; 0] = [];
        assert_eq!(neorf_ownership_from_names(&none), NeoRFOwnership::Unknown);
    }

    #[test]
    fn account_serializes_like_the_javascript_shape() {
        let account = NeoRFAccount {
            account_id: "account:test".into(),
            access_token: "mc".into(),
            client_token: "ct".into(),
            uuid: "id".into(),
            name: "NeoRF_Tester".into(),
            refresh_token: Some("rt".into()),
            user_properties: "{}".into(),
            meta: NeoRFAccountMeta::xbox(
                1,
                NeoRFOwnership::GamePass,
                vec!["product_game_pass_pc".into()],
            ),
            xbox_account: Some(NeoRFXboxAccount {
                xuid: Some("x".into()),
                gamertag: Some("g".into()),
                age_group: Some("Adult".into()),
            }),
            profile: NeoRFAccountProfile::default(),
            client_id: None,
            auth_server: None,
            user_info: None,
            authlib_server: None,
        };
        let json = serde_json::to_value(&account).unwrap();
        assert_eq!(json["meta"]["type"], "Xbox");
        assert_eq!(json["meta"]["ownership"], "game_pass");
        assert_eq!(json["meta"]["access_token_expires_in"], 1);
        assert!(json["meta"].get("online").is_none());
        assert_eq!(json["xboxAccount"]["ageGroup"], "Adult");
        assert_eq!(json["refresh_token"], "rt");
        assert_eq!(json["user_properties"], "{}");
        assert!(json.get("clientId").is_none());
        assert!(json.get("user_info").is_none());
        assert!(json.get("authlib_server").is_none());
        assert!(json["profile"]["skins"].is_array());
        let back: NeoRFAccount = serde_json::from_value(json).unwrap();
        assert_eq!(back, account);
        assert!(back.is_game_pass());
    }
}
