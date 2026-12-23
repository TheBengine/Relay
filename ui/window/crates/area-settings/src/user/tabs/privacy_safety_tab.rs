// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/PrivacySafetyTab.tsx and privacy_safety_tab/PrivacySafetyTabInline.tsx

//! Fluxer's parts of this page ask for things Relay does not offer, so only their empty box is left above Relay's own.

use css::TabInline as styles;
use state::user::settings_utils::settings_tab_components::{get_settings_tab_addition, SettingsTabPage};
use ui::dialogs::shared::{SettingsTabContainer, SettingsTabContent};
use view::prelude::*;

#[component]
pub fn PrivacySafetyTab(page: SettingsTabPage) -> Node {
    jsx! {
        <SettingsTabContainer>
            <SettingsTabContent>
                <div className={styles::container} data-flx="user.privacy-safety-tab.privacy-dashboard-content.container" />
                {get_settings_tab_addition(page)}
            </SettingsTabContent>
        </SettingsTabContainer>
    }
}
