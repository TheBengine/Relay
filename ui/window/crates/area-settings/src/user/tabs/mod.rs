// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs

mod account_security_tab;
mod blocked_users_tab;
mod devices_tab;
mod my_profile_tab;
mod notifications_tab;
mod privacy_safety_tab;
mod selectable_settings_list;

use state::user::settings_utils::settings_tab_components::{register_inline_settings_tab, register_settings_tab};
use ui::Trans;
use view::prelude::*;

/// A text of the catalogue, wrapped as the source's `<Trans>` wraps it.
pub fn said(text: impl Into<Str>) -> Node {
    let text = text.into();
    jsx! { <Trans>{text}</Trans> }
}

/// Hands the pages to the settings window.
pub fn register() {
    register_settings_tab("account_security", |page| jsx! { <account_security_tab::AccountSecurityTab page={page} /> });
    register_settings_tab("my_profile", |_| jsx! { <my_profile_tab::MyProfileTab /> });
    register_settings_tab("privacy_safety", |page| jsx! { <privacy_safety_tab::PrivacySafetyTab page={page} /> });
    register_settings_tab("notifications", |_| jsx! { <notifications_tab::NotificationsTab /> });
    register_inline_settings_tab("notifications", |_| jsx! { <notifications_tab::NotificationsInlineContent /> });
}
