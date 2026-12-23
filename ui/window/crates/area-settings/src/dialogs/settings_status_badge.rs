// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/SettingsStatusBadge.tsx

use css::SettingsStatusBadge as styles;
use state::user::settings_utils::settings_metadata::{is_settings_item_experimental, is_settings_item_new};
use view::prelude::*;

#[component]
pub fn SettingsStatusBadge(is_new: bool) -> Node {
    let (class, label) = if is_new { (styles::new, "NEW") } else { (styles::experimental, "EXPERIMENTAL") };
    jsx! { <span className={cx![styles::badge, class]} data-flx="user.settings-status-badge.badge">{label}</span> }
}

#[component]
pub fn SettingsItemStatusBadges(added_at: Option<&'static str>, badges: &'static [&'static str], user_created_at: Option<f64>) -> Node {
    let is_new = is_settings_item_new(added_at, base::time::now(), user_created_at);
    let is_experimental = is_settings_item_experimental(badges);
    if !is_new && !is_experimental {
        return Node::Empty;
    }
    jsx! {
        <span className={styles::badges} data-flx="user.settings-status-badge.badges">
            {is_new.then(|| jsx! { <SettingsStatusBadge isNew /> })}
            {is_experimental.then(|| jsx! { <SettingsStatusBadge /> })}
        </span>
    }
}
