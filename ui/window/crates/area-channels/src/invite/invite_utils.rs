// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/invite/utils/InviteUtils.ts, the part about channels; links to invitations are in `state`

use base::constants::channel_constants::{channel_types, GUILD_TEXT_BASED_CHANNEL_TYPES};
use base::{Id, Permissions};
use state::channel::channel_ordering::compare_channel_ordering;
use state::permissions::permission::On;
use state::threads::thread_action_rules::is_sync_excluded_channel_id;
use state::{channels, guilds, permission, selected_channel, Channel, Guild};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use view::Str;

/// The text channels, then those to talk in.
fn in_group_order(channels: &[Rc<Channel>]) -> impl Iterator<Item = Rc<Channel>> + '_ {
    use channel_types::{GUILD_ANNOUNCEMENT, GUILD_LINK, GUILD_TEXT};
    let text = channels.iter().filter(|channel| matches!(channel.kind, GUILD_TEXT | GUILD_ANNOUNCEMENT | GUILD_LINK));
    text.chain(channels.iter().filter(|channel| channel.is_voice_like())).cloned()
}

fn in_channel_list_order(channels: &[Rc<Channel>]) -> Vec<Rc<Channel>> {
    let known: HashSet<Id> = channels.iter().map(|channel| channel.id).collect();
    let mut ordered = channels.to_vec();
    ordered.sort_by(|a, b| compare_channel_ordering(a, b));
    let mut categories = Vec::new();
    let mut roots = Vec::new();
    let mut inside: HashMap<Id, Vec<Rc<Channel>>> = HashMap::new();
    for channel in ordered {
        match channel.parent_id {
            _ if channel.is_guild_category() => categories.push(channel),
            None => roots.push(channel),
            Some(parent) if known.contains(&parent) => inside.entry(parent).or_default().push(channel),
            Some(_) => {}
        }
    }
    let mut all: Vec<_> = in_group_order(&roots).collect();
    for category in categories {
        all.extend(in_group_order(inside.get(&category.id).map_or(&[], Vec::as_slice)));
    }
    all
}

fn can_be_invited_to(channel: &Channel) -> bool {
    GUILD_TEXT_BASED_CHANNEL_TYPES.contains(&channel.kind) && can_invite_to_channel(Some(channel.id), channel.guild_id)
}

/// The channel that is open, or the first one people can be invited to.
pub fn get_invitable_channel_id(guild_id: Id) -> Option<Id> {
    let selected = selected_channel().selected_channel_ids().get(&guild_id);
    let selected = selected.and_then(|id| channels().get_channel(id)).filter(|channel| can_be_invited_to(channel));
    selected.map(|channel| channel.id).or_else(|| get_default_community_invite_channel_id(guild_id))
}

pub fn get_default_community_invite_channel_id(guild_id: Id) -> Option<Id> {
    let ordered = in_channel_list_order(&channels().get_guild_channels(guild_id));
    ordered.iter().find(|channel| can_be_invited_to(channel)).map(|channel| channel.id)
}

fn is_channel_visible_to_everyone(channel: &Channel, guild: &Guild) -> bool {
    channel.overwrite(guild.id).is_none_or(|overwrite| !overwrite.deny.has(Permissions::VIEW_CHANNEL))
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct InviteCapability {
    pub can_invite: bool,
    /// Only the community's own address can be given away.
    pub vanity_url_code: Option<Str>,
}

pub fn get_invite_capability(channel_id: Option<Id>, guild_id: Option<Id>) -> InviteCapability {
    let (Some(channel_id), Some(guild_id)) = (channel_id, guild_id) else { return InviteCapability::default() };
    if is_sync_excluded_channel_id(Some(channel_id)) {
        return InviteCapability::default();
    }
    if permission().can(Permissions::CREATE_INSTANT_INVITE, On::either(Some(channel_id), Some(guild_id))) {
        return InviteCapability { can_invite: true, vanity_url_code: None };
    }
    let guild = guilds().get_guild(guild_id);
    let channel = channels().get_channel(channel_id);
    let vanity = guild.zip(channel).filter(|(guild, channel)| is_channel_visible_to_everyone(channel, guild));
    let vanity = vanity.and_then(|(guild, _)| guild.vanity_url_code.clone()).filter(|code| !code.is_empty());
    InviteCapability { can_invite: vanity.is_some(), vanity_url_code: vanity }
}

pub fn can_invite_to_channel(channel_id: Option<Id>, guild_id: Option<Id>) -> bool {
    get_invite_capability(channel_id, guild_id).can_invite
}
