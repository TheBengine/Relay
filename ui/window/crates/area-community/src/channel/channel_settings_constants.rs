// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/ChannelSettingsConstants.ts and
// channel/utils/ChannelSettingsModalUtils.ts

use super::permissions::channel_permissions_tab::ChannelPermissionsTab;
use super::tabs::{channel_invites_tab, channel_webhooks_tab};
use crate::forum::forum_overview_tab::ChannelOverviewTabForType;
use crate::dialogs::desktop_entity_settings_view::Tab;
use base::constants::channel_constants::channel_types;
use base::{Id, Permissions};
use icons::*;
use state::{permission, Channel};
use view::prelude::*;

pub const CHANNEL_SETTINGS: &str = "Channel settings";
pub const CATEGORY_SETTINGS: &str = "Category settings";

#[derive(Clone, Copy, PartialEq)]
pub struct ChannelSettingsTab {
    pub kind: Tab,
    pub label: &'static str,
    pub icon: IconRef,
    permission: Permissions,
}

const fn tab(kind: Tab, label: &'static str, icon: IconRef, permission: Permissions) -> ChannelSettingsTab {
    ChannelSettingsTab { kind, label, icon, permission }
}

const TABS: [ChannelSettingsTab; 4] = [
    tab("overview", "Overview", GearIcon::ICON, Permissions::MANAGE_CHANNELS),
    tab("permissions", "Permissions", ShieldIcon::ICON, Permissions::MANAGE_ROLES),
    tab("invites", "Invites", TicketIcon::ICON, Permissions::MANAGE_CHANNELS),
    tab("webhooks", "Webhooks", WebhooksLogoIcon::ICON, Permissions::MANAGE_WEBHOOKS),
];

/// "Channel settings > Webhooks"
pub fn webhooks_path() -> String {
    format!("{CHANNEL_SETTINGS} > {}", TABS[3].label)
}

pub fn get_available_tabs(channel: &Channel) -> Vec<ChannelSettingsTab> {
    let may = |permissions| permission().can(permissions, channel);
    let fits = |tab: &ChannelSettingsTab| match channel.kind {
        channel_types::GUILD_CATEGORY => matches!(tab.kind, "overview" | "permissions"),
        channel_types::GUILD_LINK => tab.kind != "webhooks",
        _ => true,
    };
    let by_region = channel.is_voice_like() && may(Permissions::UPDATE_RTC_REGION);
    TABS.into_iter().filter(|tab| fits(tab) && (may(tab.permission) || (tab.kind == "overview" && by_region))).collect()
}

pub fn get_channel_settings_tab_component(tab: Tab, channel_id: Id) -> Node {
    match tab {
        "overview" => jsx! { <ChannelOverviewTabForType key={tab} channelId={channel_id} /> },
        "permissions" => jsx! { <ChannelPermissionsTab key={tab} channelId={channel_id} /> },
        "invites" => jsx! { <channel_invites_tab::ChannelInvitesTab key={tab} channelId={channel_id} /> },
        "webhooks" => jsx! { <channel_webhooks_tab::ChannelWebhooksTab key={tab} channelId={channel_id} /> },
        _ => Node::Empty,
    }
}
