// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared

// TODO: SettingsSection needs RelayHidden and the registry of settings sections; it belongs to area-settings.

mod copy_link_section;
mod settings_tab_layout;
mod status_slate;

pub use copy_link_section::CopyLinkSection;
pub use settings_tab_layout::{SettingsTabContainer, SettingsTabContent, SettingsTabSection};
pub use status_slate::{StatusAction, StatusSlate};
