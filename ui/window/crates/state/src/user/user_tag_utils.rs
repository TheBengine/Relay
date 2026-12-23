// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/utils/UserTagUtils.ts

use crate::runtime_config;
use base::Str;

/// `unique_usernames`: what this server does when `None`.
pub fn should_show_discriminator(discriminator: &str, bot: bool, unique_usernames: Option<bool>) -> bool {
    let zeros = !discriminator.is_empty() && discriminator.bytes().all(|byte| byte == b'0');
    !unique_usernames.unwrap_or_else(|| runtime_config().uses_unique_usernames()) || bot || !zeros
}

pub fn format_user_tag(username: &str, discriminator: &str, bot: bool, unique_usernames: Option<bool>) -> Str {
    if should_show_discriminator(discriminator, bot, unique_usernames) {
        format!("{username}#{discriminator}").into()
    } else {
        username.to_string().into()
    }
}
