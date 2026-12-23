// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/commands/OwnProfileBadgesCommands.ts

use crate::user::user::User;
use crate::user::{profile_utils::warm_profile_badge_images, user_profile_commands};
use crate::{own_profile_badges, users};
use base::wire::ProfileBadgePreviewRequest;
use base::Str;
use host::log::Logger;
use std::cell::Cell;

const LOGGER: Logger = Logger::new("OwnProfileBadges");
const PROFILE_BADGE_KINDS: [&str; 8] =
    ["staff", "partner", "bug_hunter", "operator_pass", "visionary", "visionary_number", "plutonium", "premium"];

thread_local! {
    static PENDING: Cell<bool> = const { Cell::new(false) };
    static AGAIN: Cell<bool> = const { Cell::new(false) };
}

/// `isProfileBadgeKey` of `BadgeConstants.ts`.
pub fn is_profile_badge_key(key: &str) -> bool {
    let custom = |id: &str| (1..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit());
    PROFILE_BADGE_KINDS.contains(&key) || key.strip_prefix("custom:").is_some_and(custom)
}

/// Changes when the settings that decide about the badges change. Those of premium and passes are left out.
pub fn profile_badge_settings_key(settings: &ProfileBadgePreviewRequest) -> Str {
    let mut hidden: Vec<&str> =
        settings.hidden_profile_badges.value().into_iter().flatten().map(Str::as_str).filter(|key| is_profile_badge_key(key)).collect();
    hidden.sort_unstable();
    hidden.join(",").into()
}

pub fn saved_profile_badge_settings_key(user: &User) -> Str {
    profile_badge_settings_key(&ProfileBadgePreviewRequest { hidden_profile_badges: user.hidden_profile_badges.clone() })
}

async fn load() {
    let Some(user) = users().current_user() else { return };
    let settings_key = saved_profile_badge_settings_key(&user);
    let store = own_profile_badges();
    store.begin_load(user.id);
    match user_profile_commands::preview_badges(&ProfileBadgePreviewRequest::default(), None).await {
        Ok(value) if users().current_user().is_some_and(|now| now.id == user.id) => {
            warm_profile_badge_images(&value.own_badges);
            store.set_value(user.id, settings_key, value);
        }
        Ok(_) => store.finish_load(),
        Err(error) => {
            store.finish_load();
            if !error.is_aborted() {
                LOGGER.warn(format!("Failed to load your badges: {}", error.message));
            }
        }
    }
}

/// Asks the server; when it is asked already, once more after that.
pub fn refresh() {
    if PENDING.replace(true) {
        AGAIN.set(true);
        return;
    }
    view::spawn(async {
        loop {
            AGAIN.set(false);
            load().await;
            if !AGAIN.get() {
                break;
            }
        }
        PENDING.set(false);
    });
}

pub fn refresh_if_settings_changed() {
    let Some(user) = users().current_user() else { return };
    let store = own_profile_badges();
    if store.loaded_for_user_id() == Some(user.id) && store.settings_key() != Some(saved_profile_badge_settings_key(&user)) {
        refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::wire::Field;

    #[test]
    fn only_known_badges_count() {
        let hidden = ["staff", "custom:12", "custom:x", "custom:", "nothing", "partner"].map(Str::from).to_vec();
        let key = profile_badge_settings_key(&ProfileBadgePreviewRequest { hidden_profile_badges: Field::Is(hidden) });
        assert_eq!(key, "custom:12,partner,staff");
    }
}
