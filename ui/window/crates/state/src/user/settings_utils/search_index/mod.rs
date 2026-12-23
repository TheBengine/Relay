// SPDX-License-Identifier: AGPL-3.0-or-later
// Written by scripts/settings_tables.mjs. Do not edit.

use super::settings_metadata::Setting;

mod accessibility_index;
mod account_security_index;
mod advanced_settings_index;
mod appearance_index;
mod authorized_apps_index;
mod blocked_users_index;
mod chat_settings_index;
mod client_developer_settings_index;
mod devices_index;
mod keybinds_index;
mod language_index;
mod my_profile_index;
mod notifications_index;
mod themes_index;

pub const ALL: &[&[Setting]] = &[
    my_profile_index::ROWS,
    account_security_index::ROWS,
    authorized_apps_index::ROWS,
    blocked_users_index::ROWS,
    devices_index::ROWS,
    appearance_index::ROWS,
    themes_index::ROWS,
    notifications_index::ROWS,
    chat_settings_index::ROWS,
    accessibility_index::ROWS,
    language_index::ROWS,
    keybinds_index::ROWS,
    advanced_settings_index::ROWS,
    client_developer_settings_index::ROWS,
];
