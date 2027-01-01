use serde::{Deserialize, Serialize};

use crate::foundation::time;
use crate::providers::authlib::NeoRFAuthServer;
use crate::providers::mojang::{NeoRFCape, NeoRFSkin};

const NEORF_EXPIRY_MARGIN_MILLIS: u64 = 60_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NeoRFAccount {
    #[serde(default)]
    pub account_id: String,
    pub access_token: String,
    pub client_token: String,
    pub uuid: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    pub user_properties: String,
    pub meta: NeoRFAccountMeta,
    #[serde(
        rename = "xboxAccount",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub xbox_account: Option<NeoRFXboxAccount>,
    #[serde(default)]
    pub profile: NeoRFAccountProfile,
    #[serde(rename = "clientId", default, skip_serializing_if = "Option::is_none")]
    pub client_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth_server: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_info: Option<NeoRFAzAuthUserInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authlib_server: Option<NeoRFAuthServer>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeoRFAccountMeta {
    #[serde(rename = "type")]
    pub kind: NeoRFAccountType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub online: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_token_expires_in: Option<u64>,
    #[serde(default)]
    pub demo: bool,
    #[serde(default)]
    pub ownership: NeoRFOwnership,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entitlements: Vec<String>,
}

impl NeoRFAccountMeta {
    pub fn xbox(
        access_token_expires_in: u64,
        ownership: NeoRFOwnership,
        entitlements: Vec<String>,
    ) -> Self {
        Self {
            kind: NeoRFAccountType::Xbox,
            online: None,
            access_token_expires_in: Some(access_token_expires_in),
            demo: false,
            ownership,
            entitlements,
        }
    }

    pub fn offline(kind: NeoRFAccountType, online: bool) -> Self {
        Self {
            kind,
            online: Some(online),
            access_token_expires_in: None,
            demo: false,
            ownership: NeoRFOwnership::Unknown,
            entitlements: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NeoRFAccountType {
    Xbox,
    Mojang,
    #[serde(rename = "AZauth")]
    AzAuth,
    Authlib,
}

impl NeoRFAccountType {
    pub fn name(self) -> &'static str {
        match self {
            Self::Xbox => "Xbox",
            Self::Mojang => "Mojang",
            Self::AzAuth => "AZauth",
            Self::Authlib => "Authlib",
        }
    }

    pub fn user_type(self) -> &'static str {
        match self {
            Self::Xbox => "msa",
            Self::Mojang => "Mojang",
            Self::AzAuth => "AZauth",
            Self::Authlib => "msa",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeoRFXboxAccount {
    pub xuid: Option<String>,
    pub gamertag: Option<String>,
    #[serde(rename = "ageGroup")]
    pub age_group: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeoRFAccountProfile {
    #[serde(default)]
    pub skins: Vec<NeoRFSkin>,
    #[serde(default)]
    pub capes: Vec<NeoRFCape>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NeoRFAzAuthUserInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banned: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub money: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NeoRFOwnership {
    Owned,
    GamePass,
    #[default]
    Unknown,
}

impl NeoRFAccount {
    pub fn new_id() -> String {
        let mut bytes = [0u8; 16];
        rand::fill(&mut bytes);
        let mut id = String::with_capacity(36);
        id.push_str("account:");
        for byte in bytes {
            id.push_str(&format!("{byte:02x}"));
        }
        id
    }

    pub fn ensure_id(&mut self) -> String {
        if self.account_id.is_empty() {
            self.account_id = Self::new_id();
        }
        self.account_id.clone()
    }

    pub fn kind(&self) -> NeoRFAccountType {
        self.meta.kind
    }

    pub fn is_expired(&self) -> bool {
        match self.meta.access_token_expires_in {
            Some(expires_at) => {
                time::neorf_unix_now_millis().saturating_add(NEORF_EXPIRY_MARGIN_MILLIS)
                    >= expires_at
            }
            None => false,
        }
    }

    pub fn is_game_pass(&self) -> bool {
        self.meta.ownership == NeoRFOwnership::GamePass
    }

    pub fn xuid(&self) -> Option<&str> {
        self.xbox_account
            .as_ref()
            .and_then(|xbox| xbox.xuid.as_deref())
            .filter(|xuid| !xuid.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_types_map_to_node_user_types() {
        assert_eq!(NeoRFAccountType::Xbox.user_type(), "msa");
        assert_eq!(NeoRFAccountType::Mojang.user_type(), "Mojang");
        assert_eq!(NeoRFAccountType::AzAuth.user_type(), "AZauth");
        assert_eq!(NeoRFAccountType::Authlib.user_type(), "msa");
        assert_eq!(
            serde_json::to_string(&NeoRFAccountType::AzAuth).unwrap(),
            "\"AZauth\""
        );
        assert_eq!(
            serde_json::to_string(&NeoRFAccountType::Xbox).unwrap(),
            "\"Xbox\""
        );
    }

    #[test]
    fn expiry_only_applies_to_accounts_with_a_deadline() {
        let mut meta = NeoRFAccountMeta::offline(NeoRFAccountType::Mojang, false);
        let account = NeoRFAccount {
            account_id: String::new(),
            access_token: "a".into(),
            client_token: "c".into(),
            uuid: "u".into(),
            name: "n".into(),
            refresh_token: None,
            user_properties: "{}".into(),
            meta: meta.clone(),
            xbox_account: None,
            profile: NeoRFAccountProfile::default(),
            client_id: None,
            auth_server: None,
            user_info: None,
            authlib_server: None,
        };
        assert!(!account.is_expired());
        assert_eq!(account.xuid(), None);
        meta.access_token_expires_in = Some(1);
        let expired = NeoRFAccount { meta, ..account };
        assert!(expired.is_expired());
    }
}
