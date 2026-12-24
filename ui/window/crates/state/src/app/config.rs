// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/config/Config.ts

//! The version of the window: that of Relay, which `scripts/build.sh` hands over.

pub const BUILD_VERSION: &str = match option_env!("RELAY_WINDOW_VERSION") {
    Some(version) => version,
    None => "dev",
};
