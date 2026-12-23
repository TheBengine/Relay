// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared

mod copy_link_section;
mod settings_section;
mod settings_tab_layout;
mod status_slate;

pub use copy_link_section::CopyLinkSection;
pub use settings_section::SettingsSection;
pub use settings_tab_layout::{SettingsTabContainer, SettingsTabContent, SettingsTabSection};
pub use status_slate::{StatusAction, StatusSlate};
