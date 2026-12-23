// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/GuildInvitesTab.tsx

use crate::invites::{invite_parts, invites_load_failed};
use crate::said;
use base::{texts, tr, Id, Permissions};
use css::GuildInvitesTab as styles;
use icons::{UserPlusIcon, WarningCircleIcon};
use state::guild::guild_commands;
use state::invite::invites::FetchStatus;
use state::permissions::permission::On;
use state::{invites, permission, slots};
use ui::components::Spinner;
use ui::dialogs::shared::status_slate::{StatusAction, StatusSlate};
use view::prelude::*;

fn fetch(guild_id: Id) {
    view::spawn(async move {
        if guild_commands::fetch_guild_invites(guild_id).await.is_err() {
            invites_load_failed();
        }
    });
}

#[component]
pub fn GuildInvitesTab(guild_id: Id) -> Node {
    let status = invites().get_guild_invites_fetch_status(guild_id);
    let found = invites().guild_invites(guild_id);
    let show_created = use_state(|| false);
    use_effect((status, guild_id), move || {
        if status == FetchStatus::Idle {
            fetch(guild_id);
        }
    });
    let can_manage_guild = permission().can(Permissions::MANAGE_GUILD, On::Guild(guild_id));
    let list = match (status, found) {
        (FetchStatus::Pending, _) => jsx! {
            <div className={styles::spinnerContainer} data-flx="guild.guild-tabs.guild-invites-tab.spinner-container"><Spinner /></div>
        },
        (FetchStatus::Success, Some(found)) if !found.is_empty() => {
            let parts = invite_parts(&found, true, show_created);
            jsx! {
                <div className={styles::invitesContainer} data-flx="guild.guild-tabs.guild-invites-tab.invites-container">
                    {parts.toggle}
                    <div className={styles::inviteList} data-flx="guild.guild-tabs.guild-invites-tab.invite-list">
                        {parts.header}
                        <div className={styles::inviteItems} data-flx="guild.guild-tabs.guild-invites-tab.invite-items">{parts.items}</div>
                    </div>
                </div>
            }
        }
        (FetchStatus::Success, Some(_)) => jsx! {
            <StatusSlate icon={UserPlusIcon::ICON} title={said(tr!("No invite links"))} fullHeight
                description={said(tr!("This community doesn't have any invite links yet. Go to a channel and create an invite to invite people."))} />
        },
        (FetchStatus::Error, _) => jsx! {
            <StatusSlate icon={WarningCircleIcon::ICON} title={said(tr!("Failed to load invites"))} fullHeight
                description={said(tr!("There was an error loading the invites. Try again."))}
                actions={vec![StatusAction { fit_content: false, ..StatusAction::new(texts::TRY_AGAIN, move || fetch(guild_id)) }]} />
        },
        _ => Node::Empty,
    };
    jsx! {
        <div className={styles::container} data-flx="guild.guild-tabs.guild-invites-tab.container">
            <div className={styles::header} data-flx="guild.guild-tabs.guild-invites-tab.header">
                <h2 className={styles::title} data-flx="guild.guild-tabs.guild-invites-tab.title">{said(tr!("Invites"))}</h2>
                <p className={styles::subtitle} data-flx="guild.guild-tabs.guild-invites-tab.subtitle">
                    {said(tr!("View all invites for this community. To create a new invite, go to a channel and use the invite button."))}
                </p>
            </div>
            {can_manage_guild.then(|| slots::RELAY_GUILD_SETTINGS_TAB.call(("invites", guild_id)))}
            {list}
        </div>
    }
}
