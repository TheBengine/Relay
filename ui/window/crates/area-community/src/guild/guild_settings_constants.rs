// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/{GuildSettingsConstants,GuildSettingsTabComponents}.ts and
// relay/{settings/RelaySettingsTabs.tsx,guild_admin/RelayAdminTabs.ts}

//! Without "Moderation", "Explore" and "Vanity URL": nothing behind them exists in Relay.

use super::roles::guild_roles_tab;
use super::tabs::{guild_audit_log_tab, guild_bans_tab, guild_emoji_tab, guild_stickers_tab, guild_invites_tab, guild_overview_tab, guild_webhooks_tab};
use crate::dialogs::desktop_entity_settings_view::Tab;
use base::{Id, Permissions};
use icons::*;
use state::{permission, slots, Guild};
use view::prelude::*;

pub const GUILD_SETTINGS: &str = "Community settings";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    GuildSettings,
    Expressions,
    Integrations,
    UserManagement,
}
impl Category {
    pub const ALL: [Self; 4] = [Self::GuildSettings, Self::Expressions, Self::Integrations, Self::UserManagement];

    pub fn label(self) -> Option<&'static str> {
        match self {
            Self::GuildSettings => None,
            Self::Expressions => Some("Expressions"),
            Self::Integrations => Some("Integrations"),
            Self::UserManagement => Some("People"),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct GuildSettingsTab {
    pub kind: Tab,
    pub category: Category,
    pub label: &'static str,
    pub icon: IconRef,
    /// One of these is enough; without any everybody sees it.
    permissions: &'static [Permissions],
}

const fn tab(kind: Tab, category: Category, label: &'static str, icon: IconRef, permissions: &'static [Permissions]) -> GuildSettingsTab {
    GuildSettingsTab { kind, category, label, icon, permissions }
}

const TABS: &[GuildSettingsTab] = {
    use Category::*;
    use Permissions as P;
    &[
        tab("overview", GuildSettings, "Overview", GearIcon::ICON, &[P::MANAGE_GUILD]),
        tab("roles", GuildSettings, "Roles", ShieldIcon::ICON, &[P::MANAGE_ROLES]),
        tab("audit_log", GuildSettings, "Activity log", BookOpenIcon::ICON, &[P::VIEW_AUDIT_LOG]),
        tab("emoji", Expressions, "Emoji", SmileyIcon::ICON, &[P::CREATE_EXPRESSIONS, P::MANAGE_EXPRESSIONS]),
        tab("stickers", Expressions, "Stickers", StickerIcon::ICON, &[P::CREATE_EXPRESSIONS, P::MANAGE_EXPRESSIONS]),
        tab("webhooks", Integrations, "Webhooks", WebhooksLogoIcon::ICON, &[P::MANAGE_WEBHOOKS]),
        tab("members", UserManagement, "Members", UserIcon::ICON, &[P::MANAGE_GUILD]),
        tab("invites", UserManagement, "Invites", TicketIcon::ICON, &[P::MANAGE_GUILD]),
        tab("bans", UserManagement, "Bans", ProhibitIcon::ICON, &[P::BAN_MEMBERS]),
        // Relay's own
        tab("relay_hosting", GuildSettings, "Hosting", HardDrivesIcon::ICON, &[P::ADMINISTRATOR]),
        tab("relay_hosts", GuildSettings, "Hosts", UsersThreeIcon::ICON, &[]),
        tab("relay_backups", GuildSettings, "Backups", CloudArrowUpIcon::ICON, &[P::ADMINISTRATOR]),
        tab("relay_uploads", GuildSettings, "File limits", FileArrowUpIcon::ICON, &[P::ADMINISTRATOR]),
        tab("relay_chat_features", Integrations, "Chat features", SparkleIcon::ICON, &[P::ADMINISTRATOR]),
        tab("relay_discord", Integrations, "Discord sharing", DiscordLogoIcon::ICON, &[P::ADMINISTRATOR]),
        // Whoever may remove people reads the reports.
        tab("relay_reports", GuildSettings, "Reports", FlagIcon::ICON, &[P::KICK_MEMBERS]),
    ]
};

/// Those that this person may see.
pub fn get_guild_settings_tabs(guild: &Guild) -> Vec<GuildSettingsTab> {
    let may = |tab: &&GuildSettingsTab| tab.permissions.is_empty() || tab.permissions.iter().any(|one| permission().can(*one, guild));
    TABS.iter().filter(may).copied().collect()
}

pub fn get_guild_settings_tab_component(tab: Tab, guild_id: Id) -> Node {
    match tab {
        "overview" => jsx! { <guild_overview_tab::GuildOverviewTab key={tab} guildId={guild_id} /> },
        "webhooks" => jsx! { <guild_webhooks_tab::GuildWebhooksTab key={tab} guildId={guild_id} /> },
        "invites" => jsx! { <guild_invites_tab::GuildInvitesTab key={tab} guildId={guild_id} /> },
        "audit_log" => jsx! { <guild_audit_log_tab::GuildAuditLogTab key={tab} guildId={guild_id} /> },
        "emoji" => jsx! { <guild_emoji_tab::GuildEmojiTab key={tab} guildId={guild_id} /> },
        "stickers" => jsx! { <guild_stickers_tab::GuildStickersTab key={tab} guildId={guild_id} /> },
        "bans" => jsx! { <guild_bans_tab::GuildBansTab key={tab} guildId={guild_id} /> },
        "roles" => jsx! { <guild_roles_tab::GuildRolesTab key={tab} guildId={guild_id} /> },
        "members" => Node::Empty,
        _ => slots::RELAY_GUILD_SETTINGS_TAB.call((tab, guild_id)),
    }
}
