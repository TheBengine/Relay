// SPDX-License-Identifier: AGPL-3.0-or-later

mod access_check_section;
mod encryption;
mod relay_connections_tab;
mod relay_encryption_tab;
pub mod relay_panel;
pub mod relay_restart;
mod relay_voice_video_tab;
pub mod voice;

use state::user::settings_utils::settings_tab_components::{register_settings_tab, register_settings_tab_addition, SettingsTabPage};
use crate::relay::components::relay_controls::said;
use ui::dialogs::shared::SettingsTabContainer;
use ui::warning_alert::WarningAlert;
use view::prelude::*;

/// Hands the pages to the settings window, as RelaySettingsTabs.ts does.
pub fn register() {
    register_settings_tab("relay_encryption", |page| {
        jsx! { <relay_encryption_tab::RelayEncryptionTab initialSubtab={page.initial_subtab} /> }
    });
    register_settings_tab("relay_connections", |_| jsx! { <relay_connections_tab::RelayConnectionsTab /> });
    register_settings_tab("voice_video", |_| jsx! { <relay_voice_video_tab::RelayVoiceVideoTab /> });
    let panel = |panel: &'static str| {
        move |page: SettingsTabPage| jsx! { <relay_panel::RelayPanel panel={panel} tabId={page.tab} /> }
    };
    register_settings_tab("relay_storage", panel("storage"));
    register_settings_tab("relay_updates", panel("updates"));
    register_settings_tab("relay_help", panel("help"));
    register_settings_tab_addition("account_security", panel("account"));
    register_settings_tab_addition("privacy_safety", panel("this_pc"));
    register_settings_tab_addition("advanced_settings", panel("desktop"));
}

pub fn access_check(channel: base::Id) -> Node {
    jsx! { <access_check_section::AccessCheckSection channel={channel} /> }
}

pub fn sounds_section(id: Str) -> Node {
    jsx! { <voice::sounds_section::SoundsSection id={id} /> }
}

/// Instead of a page while there is no core to ask.
fn not_connected(title: &'static str) -> Node {
    jsx! {
        <SettingsTabContainer>
            <WarningAlert title={said(title)}>{said("This window is not connected to Relay.")}</WarningAlert>
        </SettingsTabContainer>
    }
}
