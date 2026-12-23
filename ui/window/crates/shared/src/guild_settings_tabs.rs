// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/GuildSettingsConstants.ts and relay/settings/RelaySettingsTabs.tsx.
// Left out: "Explore" and the vanity address, which Relay's communities never have.

use base::{tr, Id, Permissions, Str};
use icons::{self, IconRef};
use state::permission;
use state::permissions::permission::On;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GuildSettingsCategory {
    GuildSettings,
    Expressions,
    Integrations,
    UserManagement,
}
impl GuildSettingsCategory {
    pub fn label(self) -> Str {
        match self {
            Self::GuildSettings => Str::default(),
            Self::Expressions => tr!("Expressions"),
            Self::Integrations => tr!("Integrations"),
            Self::UserManagement => tr!("People"),
        }
    }
}

#[derive(Clone)]
pub struct GuildSettingsTab {
    pub id: &'static str,
    pub category: GuildSettingsCategory,
    pub label: Str,
    pub icon: IconRef,
    /// One of these is enough; everybody sees a tab without any.
    pub permissions: &'static [Permissions],
}

pub fn get_guild_settings_tabs() -> Vec<GuildSettingsTab> {
    use GuildSettingsCategory::*;
    const MANAGE: &[Permissions] = &[Permissions::MANAGE_GUILD];
    const EXPRESSIONS: &[Permissions] = &[Permissions::CREATE_EXPRESSIONS, Permissions::MANAGE_EXPRESSIONS];
    const ADMIN: &[Permissions] = &[Permissions::ADMINISTRATOR];
    let tab = |id, category, label, icon, permissions| GuildSettingsTab { id, category, label, icon, permissions };
    vec![
        tab("overview", GuildSettings, tr!("Overview"), icons::GearIcon::ICON, MANAGE),
        tab("roles", GuildSettings, tr!("Roles"), icons::ShieldIcon::ICON, &[Permissions::MANAGE_ROLES]),
        tab("moderation", GuildSettings, tr!("Moderation"), icons::HammerIcon::ICON, MANAGE),
        tab("audit_log", GuildSettings, tr!("Activity log"), icons::BookOpenIcon::ICON, &[Permissions::VIEW_AUDIT_LOG]),
        tab("emoji", Expressions, tr!("Emoji"), icons::SmileyIcon::ICON, EXPRESSIONS),
        tab("stickers", Expressions, tr!("Stickers"), icons::StickerIcon::ICON, EXPRESSIONS),
        tab("webhooks", Integrations, tr!("Webhooks"), icons::WebhooksLogoIcon::ICON, &[Permissions::MANAGE_WEBHOOKS]),
        tab("members", UserManagement, tr!("Members"), icons::UserIcon::ICON, MANAGE),
        tab("invites", UserManagement, tr!("Invites"), icons::TicketIcon::ICON, MANAGE),
        tab("bans", UserManagement, tr!("Bans"), icons::ProhibitIcon::ICON, &[Permissions::BAN_MEMBERS]),
        tab("relay_hosting", GuildSettings, tr!("Hosting"), icons::HardDrivesIcon::ICON, ADMIN),
        tab("relay_hosts", GuildSettings, tr!("Hosts"), icons::UsersThreeIcon::ICON, &[]),
        tab("relay_backups", GuildSettings, tr!("Backups"), icons::CloudArrowUpIcon::ICON, ADMIN),
        tab("relay_uploads", GuildSettings, tr!("File limits"), icons::FileArrowUpIcon::ICON, ADMIN),
        tab("relay_chat_features", Integrations, tr!("Chat features"), icons::SparkleIcon::ICON, ADMIN),
        tab("relay_discord", Integrations, tr!("Discord sharing"), icons::DiscordLogoIcon::ICON, ADMIN),
        tab("relay_reports", GuildSettings, tr!("Reports"), icons::FlagIcon::ICON, &[Permissions::KICK_MEMBERS]),
    ]
}

/// The tabs this person may open.
pub fn get_available_guild_settings_tabs(guild: Id) -> Vec<GuildSettingsTab> {
    let may = |one: &Permissions| permission().can(*one, On::either(None, Some(guild)));
    get_guild_settings_tabs().into_iter().filter(|tab| tab.permissions.is_empty() || tab.permissions.iter().any(may)).collect()
}
