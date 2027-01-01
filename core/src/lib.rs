#![allow(clippy::upper_case_acronyms)]

pub mod api;
pub mod authenticator;
pub mod brand;
pub mod checker;
pub mod foundation;
mod frb_generated;
pub mod launcher;
pub mod loader;
pub mod neorf;
pub mod network;
pub mod providers;
pub mod resolver;

#[flutter_rust_bridge::frb(init)]
pub fn neorf_init_app() {
    flutter_rust_bridge::setup_default_user_utils();
}
