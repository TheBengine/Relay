// SPDX-License-Identifier: AGPL-3.0-or-later

//! STUB: functions of other stores until their owners have written them. A store's own function goes before one of
//! these, so nothing has to change here when it comes; then this file can go.

use crate::channel::channel::Channel;
use base::{wire, Id};
use std::rc::Rc;

pub trait InitializationPending {
    fn is_stale(&self) -> bool {
        false
    }
}
impl InitializationPending for crate::app::initialization::InitializationStore {}

pub trait ChannelsPending {
    fn channels(&self) -> Vec<Rc<Channel>> {
        Vec::new()
    }
    fn get_guild_channels(&self, _guild_id: Id) -> Vec<Rc<Channel>> {
        Vec::new()
    }
}
impl ChannelsPending for crate::channel::channels::ChannelsStore {}

pub trait ChannelThreadsPending {
    fn get_thread_ids_for_parent(&self, _parent_id: Id) -> Vec<Id> {
        Vec::new()
    }
}
impl ChannelThreadsPending for crate::threads::channel_threads::ChannelThreadsStore {}

pub trait GuildMembersPending {
    fn is_membership_known(&self, _guild_id: Id, _user_id: Id) -> bool {
        false
    }
}
impl GuildMembersPending for crate::member::guild_members::GuildMembersStore {}

pub trait InvitesPending {
    fn handle_guild_invites_fetch_pending(&self, _guild_id: Id) {}
    fn handle_guild_invites_fetch_success(&self, _guild_id: Id, _invites: &[wire::Invite]) {}
    fn handle_guild_invites_fetch_error(&self, _guild_id: Id) {}
}
impl InvitesPending for crate::invite::invites::InvitesStore {}

/// Everybody may do everything, until `user::account_gates` says who may not.
#[derive(Clone, Debug, PartialEq)]
pub struct TierGateDenial {}
#[allow(dead_code)]
pub enum AccountGateResult {
    Allowed {},
    Denied(TierGateDenial),
}
pub fn can_perform(_user: Option<&crate::user::user::User>, _action: &str, _is_guild_owner: bool) -> AccountGateResult {
    AccountGateResult::Allowed {}
}
