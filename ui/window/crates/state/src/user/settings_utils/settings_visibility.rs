// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/SettingsVisibility.ts

use crate::{runtime_config, users};

pub fn should_show_claimed_account_settings() -> bool {
    users().current_user().is_none_or(|user| user.is_claimed())
}

pub fn should_show_email_account_settings() -> bool {
    !runtime_config().uses_username_sign_in() && should_show_claimed_account_settings()
}

pub fn should_show_recovery_kit_settings() -> bool {
    runtime_config().uses_username_sign_in() && should_show_claimed_account_settings()
}

pub fn should_show_friend_settings() -> bool {
    !runtime_config().friends_disabled()
}

pub fn should_show_direct_message_settings() -> bool {
    !runtime_config().direct_messages_disabled()
}

pub fn should_show_friends_and_direct_message_settings() -> bool {
    should_show_friend_settings() || should_show_direct_message_settings()
}

/// `getNativePlatformSync() === 'windows'`: what the browser says it runs on.
pub fn is_native_windows() -> bool {
    host::client_info::client_info().os_name.as_deref() == Some("Windows")
}
