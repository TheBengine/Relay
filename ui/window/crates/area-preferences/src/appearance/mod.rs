// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/AppearanceTab.tsx

mod interface;
mod messages;
mod step_slider_row;

pub use step_slider_row::nearest;

use base::tr;
use css::TabInline;
use interface::*;
use messages::*;
use state::user::user_message_descriptors::{high_dynamic_range_descriptor, interface_descriptor, streamer_mode_descriptor};
use ui::dialogs::shared::{SettingsSection, SettingsTabContainer, SettingsTabContent};
use view::prelude::*;

#[component]
fn AppearanceSections() -> Node {
    jsx! {
        <>
            <SettingsSection id="theme" title={tr!("Theme")}><ThemesLinkContent /></SettingsSection>
            <SettingsSection id="hdr" title={high_dynamic_range_descriptor()}><HdrTabContent /></SettingsSection>
            <SettingsSection id="messages" title={tr!("Messages")}><MessagesTabContent /></SettingsSection>
            <SettingsSection id="interface" title={interface_descriptor()}><InterfaceTabContent /></SettingsSection>
            <SettingsSection id="channel-list" title={tr!("Channel list")}><ChannelListTabContent /></SettingsSection>
            <SettingsSection id="active-now" title={tr!("Active now")}><ActiveNowTabContent /></SettingsSection>
            <SettingsSection id="streamer-mode" title={streamer_mode_descriptor()}><StreamerModeTabContent /></SettingsSection>
        </>
    }
}

#[component]
pub fn AppearanceTab() -> Node {
    jsx! {
        <SettingsTabContainer>
            <AppearanceTabPreview />
            <SettingsTabContent><AppearanceSections /></SettingsTabContent>
        </SettingsTabContainer>
    }
}

#[component]
pub fn AppearanceInlineContent() -> Node {
    jsx! {
        <div className={TabInline::container} data-flx="user.appearance-tab.appearance-inline-content.div"><AppearanceSections /></div>
    }
}
