// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/constants/AppConstants.ts

use base::constants::status_constants::status_types;
use base::{tr, Str};

pub fn status_until_i_change_it() -> Str {
    tr!("Until I change it")
}

pub fn get_oauth2_scope_description(scope: &str) -> Option<Str> {
    Some(match scope {
        "identify" => tr!("Access your basic profile information (username, avatar, etc.)"),
        "email" => tr!("View your email address"),
        "guilds" => tr!("View the communities you are a member of"),
        "connections" => tr!("View your connected accounts"),
        "bot" => tr!("Add a bot to a community with requested permissions"),
        _ => return None,
    })
}

pub fn get_status_type_label(status_type: &str) -> Str {
    match status_type {
        status_types::ONLINE => tr!("Online"),
        status_types::DND => tr!("Do not disturb"),
        status_types::IDLE => tr!("Idle"),
        status_types::INVISIBLE => tr!("Invisible"),
        _ => tr!("Offline"),
    }
}
