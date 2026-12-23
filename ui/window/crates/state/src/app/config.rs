// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/config/Config.ts

//! The version of the window: that of Relay, which `scripts/build.sh` hands over.

pub const BUILD_VERSION: &str = match option_env!("RELAY_WINDOW_VERSION") {
    Some(version) => version,
    None => "dev",
};

/// `stable` or `canary`; a page that does not say it is one that was built by hand.
pub fn release_channel() -> &'static str {
    #[cfg(target_arch = "wasm32")]
    {
        let meta = view::dom::document().query_selector("meta[name=\"fluxer-release-channel\"]").ok().flatten();
        if meta.and_then(|meta| meta.get_attribute("content")).as_deref() == Some("stable") {
            return "stable";
        }
    }
    "canary"
}
