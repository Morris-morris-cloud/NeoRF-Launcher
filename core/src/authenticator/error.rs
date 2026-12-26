use super::NeoRFOwnership;
use crate::network;
use crate::providers::{authlib, azauth, microsoft, mojang, xbox, yggdrasil};

#[derive(Debug, thiserror::Error)]
pub enum NeoRFError {
    #[error(transparent)]
    Network(#[from] network::NeoRFError),
    #[error(transparent)]
    Microsoft(#[from] microsoft::NeoRFError),
    #[error(transparent)]
    Xbox(#[from] xbox::NeoRFError),
    #[error(transparent)]
    Minecraft(#[from] mojang::NeoRFError),
    #[error(transparent)]
    Yggdrasil(#[from] yggdrasil::NeoRFError),
    #[error(transparent)]
    Authlib(#[from] authlib::NeoRFError),
    #[error(transparent)]
    AzAuth(#[from] azauth::NeoRFError),
    #[error("invalid url: {0}")]
    InvalidUrl(#[from] url::ParseError),
    #[error("{0}")]
    InvalidInput(String),
    #[error("the user declined the sign-in request")]
    DeviceCodeDeclined,
    #[error("the device code expired before the user signed in")]
    DeviceCodeExpired,
    #[error("the redirect url is not a valid url or has no `code` parameter")]
    InvalidRedirectUrl,
    #[error("the `state` of the redirect does not match the authorization request")]
    StateMismatch,
    #[error("authorization denied: {error} ({})", description.as_deref().unwrap_or("no description"))]
    AuthorizationDenied {
        error: String,
        description: Option<String>,
    },
    #[error(
        "microsoft did not return a refresh token; make sure the `offline_access` scope is requested"
    )]
    MissingRefreshToken,
    #[error("xbox live response did not contain a user hash")]
    MissingUserHash,
    #[error("the Xbox user hash changed during authentication")]
    XboxUserHashMismatch,
    #[error("the Microsoft profile no longer matches this account; sign in again")]
    MinecraftProfileMismatch,
    #[error(
        "this Microsoft account does not own Minecraft or have an active Game Pass entitlement"
    )]
    MinecraftNotOwned,
    #[error("{0}")]
    Injector(String),
    #[error("{}", neorf_no_profile_message(*ownership))]
    NoProfile { ownership: NeoRFOwnership },
}

fn neorf_no_profile_message(ownership: NeoRFOwnership) -> &'static str {
    match ownership {
        NeoRFOwnership::GamePass => {
            "the account has Game Pass but no Minecraft profile yet: sign in once to the official Minecraft Launcher to choose a username"
        }
        NeoRFOwnership::Owned => {
            "the account owns Minecraft but has no profile yet: sign in once to the official Minecraft Launcher to choose a username"
        }
        NeoRFOwnership::Unknown => {
            "no Minecraft profile found: the account does not own Minecraft, or has Game Pass and must sign in once to the official Minecraft Launcher"
        }
    }
}
