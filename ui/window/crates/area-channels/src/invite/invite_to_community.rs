// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/InviteMenuItems.tsx and InviteToCommunityGuard.ts

use super::invite_utils::get_default_community_invite_channel_id;
use base::{tr, Id};
use host::log::Logger;
use state::channel::private_channel_commands::ensure_dm_channel;
use state::invite::invite_commands::{self, CreateInviteParams};
use state::messaging::dm_action_error::show_dm_action_error_modal;
use state::messaging::message_commands::{self, SendMessageParams};
use state::slots::{self, InvitableCommunity, Toast};
use state::user::account_limit_utils::block_if_account_limited;
use state::{guild_members, guilds, runtime_config};
use std::cell::RefCell;
use std::collections::HashSet;

const LOG: Logger = Logger::new("InviteMenuItems");

thread_local! {
    /// Invitations on their way, so that a second press sends nothing more.
    static SENDING: RefCell<HashSet<(Id, Id)>> = RefCell::default();
}

/// Where this person is not yet and may be invited to, by name.
pub fn invitable_communities(user: Id) -> Vec<InvitableCommunity> {
    if runtime_config().direct_messages_disabled() {
        return Vec::new();
    }
    let without = guilds().get_guilds().into_iter().filter(|guild| guild_members().get_member(guild.id, user).is_none());
    let invitable = without.filter_map(|guild| {
        let channel = get_default_community_invite_channel_id(guild.id)?;
        Some(InvitableCommunity { guild: guild.id, name: guild.name.clone(), channel })
    });
    let mut found: Vec<_> = invitable.collect();
    found.sort_by(|a, b| base::time::compare(&a.name, &b.name, "", "{}"));
    found
}

async fn send_invite(user: Id, community: &InvitableCommunity) {
    // What went wrong was already shown.
    let Ok(invite) = invite_commands::create(community.channel, CreateInviteParams::default()).await else { return };
    let url = format!("{}/{}", rx::untracked(|| runtime_config().invite_endpoint()), invite.code);
    let channel = match ensure_dm_channel(user).await {
        Ok(channel) => channel,
        Err(error) => {
            LOG.error(format!("the invitation was not sent: {error}"));
            return show_dm_action_error_modal(&error);
        }
    };
    let message = SendMessageParams { content: url.into(), nonce: Id::at(base::time::now()), ..Default::default() };
    if message_commands::send(channel, message).wait().await.is_some() {
        slots::TOAST.call(Toast { kind: "success", text: tr!("Invite sent for {guildName}", guildName = community.name.clone()) });
    }
}

pub fn invite_to_community((user, community): (Id, InvitableCommunity)) {
    let key = (user, community.guild);
    if block_if_account_limited() || !SENDING.with_borrow_mut(|sending| sending.insert(key)) {
        return;
    }
    view::spawn(async move {
        send_invite(user, &community).await;
        SENDING.with_borrow_mut(|sending| sending.remove(&key));
    });
}
