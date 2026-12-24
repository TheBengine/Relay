// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/InviteMenuItems.tsx and InviteToCommunityGuard.ts

use super::invite_utils::get_default_community_invite_channel_id;
use base::{tr, Id};
use host::log::Logger;
use state::messaging::dm_action_error::show_dm_action_error_modal;
use state::relay::relay_send_invite::relay_send_invite;
use state::slots::{self, InvitableCommunity, InviteToCommunity, Toast};
use state::user::account_limit_utils::block_if_account_limited;
use state::{guild_members, guilds, runtime_config};
use std::cell::RefCell;
use std::collections::HashSet;

const LOG: Logger = Logger::new("InviteMenuItems");
/// Milliseconds after an invitation during which the same one is not sent again.
const RELEASE_DELAY: i32 = 2000;

thread_local! {
    /// Invitations on their way or just sent, so that a second press sends nothing more.
    static SENDING: RefCell<HashSet<(Id, Id)>> = RefCell::default();
}

/// Where this person is not yet and may be invited to, by name.
pub fn invitable_communities(user: Id) -> Vec<InvitableCommunity> {
    if runtime_config().direct_messages_disabled() {
        return Vec::new();
    }
    let without = guilds().get_guilds().into_iter().filter(|guild| guild_members().get_member(guild.id, user).is_none());
    let invitable = without.filter(|guild| get_default_community_invite_channel_id(guild.id).is_some());
    let mut found: Vec<_> = invitable.map(|guild| InvitableCommunity { guild: guild.id, name: guild.name.clone() }).collect();
    found.sort_by(|a, b| base::time::compare(&a.name, &b.name, "", "{}"));
    found
}

pub fn invite_to_community(InviteToCommunity { user, community, on_begin, on_done }: InviteToCommunity) {
    let key = (user, community.guild);
    if block_if_account_limited() || !SENDING.with_borrow_mut(|sending| sending.insert(key)) {
        return;
    }
    on_begin.run();
    view::spawn(async move {
        match relay_send_invite(community.guild, user, None).await {
            Ok(()) => {
                let text = tr!("Invite sent for {guildName}", guildName = community.name.clone());
                slots::TOAST.call(Toast { kind: "success", text });
            }
            Err(error) => {
                LOG.error(format!("the invitation was not sent: {error}"));
                show_dm_action_error_modal(&error);
            }
        }
        on_done.run();
        view::set_timeout(RELEASE_DELAY, move || SENDING.with_borrow_mut(|sending| { sending.remove(&key); }));
    });
}
