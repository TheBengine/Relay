// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/channel_tabs/ChannelInvitesTab.tsx

use crate::invites::{invite_parts, invites_load_failed};
use crate::said;
use base::{texts, tr, Id, Permissions};
use css::ChannelInvitesTab as styles;
use icons::{UserPlusIcon, WarningOctagonIcon};
use state::channel::channel_commands;
use state::invite::invites::FetchStatus;
use state::permissions::permission::On;
use state::{invites, permission, slots};
use ui::components::spinner::Spinner;
use ui::dialogs::shared::{StatusAction, StatusSlate};
use ui::Button;
use view::prelude::*;

fn fetch(channel_id: Id) {
    view::spawn(async move {
        if channel_commands::fetch_channel_invites(channel_id).await.is_err() {
            invites_load_failed();
        }
    });
}

#[component]
pub fn ChannelInvitesTab(channel_id: Id) -> Node {
    let status = invites().get_channel_invites_fetch_status(channel_id);
    let found = invites().channel_invites(channel_id);
    let show_created = use_state(|| false);
    use_effect((status, channel_id), move || {
        if status == FetchStatus::Idle {
            fetch(channel_id);
        }
    });
    let can_invite = permission().can(Permissions::CREATE_INSTANT_INVITE, On::Channel(channel_id));
    let create = move || slots::OPEN_INVITE.call(channel_id);
    let list = match (status, found) {
        (FetchStatus::Pending, _) => jsx! {
            <div className={styles::spinnerContainer} data-flx="channel.channel-tabs.channel-invites-tab.spinner-container"><Spinner /></div>
        },
        (FetchStatus::Success, Some(found)) if !found.is_empty() => {
            let parts = invite_parts(&found, false, show_created);
            jsx! {
                <div className={styles::invitesContainer} data-flx="channel.channel-tabs.channel-invites-tab.invites-container">
                    {parts.toggle}
                    <div className={styles::invitesList} data-flx="channel.channel-tabs.channel-invites-tab.invites-list">
                        {parts.header}
                        <div className={styles::inviteItems} data-flx="channel.channel-tabs.channel-invites-tab.invite-items">{parts.items}</div>
                    </div>
                </div>
            }
        }
        (FetchStatus::Success, Some(_)) => {
            let action = can_invite.then(|| StatusAction::new(said(tr!("Create invite")), create));
            jsx! {
                <StatusSlate icon={UserPlusIcon::ICON} title={said(tr!("No invite links"))} fullHeight
                    description={said(tr!("This channel doesn't have any invite links yet. Create one to invite people to this channel."))}
                    actions={action.into_iter().collect::<Vec<_>>()} />
            }
        }
        (FetchStatus::Error, _) => jsx! {
            <StatusSlate icon={WarningOctagonIcon::ICON} title={said(tr!("Failed to load invites"))} fullHeight
                description={said(tr!("There was an error loading the invite links for this channel. Try again."))}
                actions={vec![StatusAction::new(texts::TRY_AGAIN, move || fetch(channel_id))]} />
        },
        _ => Node::Empty,
    };
    jsx! {
        <div className={styles::container} data-flx="channel.channel-tabs.channel-invites-tab.container">
            <div data-flx="channel.channel-tabs.channel-invites-tab.div">
                <h2 className={styles::header} data-flx="channel.channel-tabs.channel-invites-tab.header">{said(tr!("Invites"))}</h2>
                <p className={styles::description} data-flx="channel.channel-tabs.channel-invites-tab.description">
                    {said(tr!("Manage invite links for this channel."))}
                </p>
            </div>
            <div className={styles::buttonGroup} data-flx="channel.channel-tabs.channel-invites-tab.button-group">
                <Button small disabled={!can_invite || status == FetchStatus::Pending} onClick={create}
                    data-flx="channel.channel-tabs.channel-invites-tab.button.create-invite">
                    {said(tr!("Create invite"))}
                </Button>
            </div>
            {list}
        </div>
    }
}
