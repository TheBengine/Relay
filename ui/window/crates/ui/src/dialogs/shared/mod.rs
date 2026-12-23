// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared

/// `user/state/ScrollSpyContext` and `user/hooks/useScrollSpy`.
pub mod scroll_spy;
pub mod settings_modal_layout;
pub mod settings_modal_layout_utils;
mod unsaved_changes_banner_content;
mod copy_link_section;
mod settings_section;
mod settings_tab_layout;
mod status_slate;

pub use copy_link_section::CopyLinkSection;
pub use settings_section::SettingsSection;
pub use settings_tab_layout::{SettingsTabContainer, SettingsTabContent, SettingsTabSection};
pub use unsaved_changes_banner_content::{UnsavedChangesBannerContent, UnsavedChangesBannerDataFlx};
pub use status_slate::{StatusAction, StatusSlate};
