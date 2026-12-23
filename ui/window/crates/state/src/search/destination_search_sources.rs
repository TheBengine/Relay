// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/utils/DestinationSearchSources.ts

//! What the stores know that a message can be forwarded to; the quick switcher goes to the same places.

use super::forward_destination_search::{
    build_forward_search_weights, ForwardChannelCandidate, ForwardChannelKind, ForwardFrequentItem, ForwardGroupDmCandidate,
    ForwardGuildCandidate, ForwardSearchWeights, ForwardUserCandidate, FrequentKind,
};
use crate::channel::channel_utils::get_dm_display_name;
use crate::notification::auto_ack_visibility::is_guild_voice_like_channel_type;
use crate::threads::thread_action_rules::can_join_thread_channel;
use crate::{
    channel_frecency, channel_threads, channels, guild_members, guilds, permission, relationships, thread_guilds, thread_memberships,
    users, Channel,
};
use base::constants::channel_constants::channel_types;
use base::constants::user_constants::relationship_types;
use base::{Id, Permissions, Str};
use rustc_hash::FxHashMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ForwardSearchCandidates {
    pub weights: ForwardSearchWeights,
    pub channels: Vec<ForwardChannelCandidate>,
    pub group_dms: Vec<ForwardGroupDmCandidate>,
    pub guilds: Vec<ForwardGuildCandidate>,
    pub users: Vec<ForwardUserCandidate>,
}

fn collect_guild_nicknames() -> FxHashMap<Id, Vec<Str>> {
    let mut nicknames: FxHashMap<Id, Vec<Str>> = FxHashMap::default();
    for guild in guilds().get_guilds() {
        for member in guild_members().get_members(guild.id) {
            if let Some(nick) = &member.nick {
                nicknames.entry(member.user.id).or_default().push(nick.clone());
            }
        }
    }
    nicknames
}

fn build_forward_user_candidates() -> Vec<ForwardUserCandidate> {
    let mut nicknames = collect_guild_nicknames();
    let known = users().get_users();
    let candidate = |user: &std::rc::Rc<crate::User>| {
        let relationship = relationships().get_relationship(user.id);
        let kind = relationship.as_ref().map(|relationship| relationship.kind);
        (kind != Some(relationship_types::BLOCKED)).then(|| ForwardUserCandidate {
            id: user.id,
            username: if user.discriminator == "0" { user.username.clone() } else { user.tag() },
            friend_alias: relationship.filter(|_| kind == Some(relationship_types::FRIEND)).and_then(|friend| friend.nickname.clone()),
            global_name: user.global_name.clone(),
            nicknames: nicknames.remove(&user.id).unwrap_or_default(),
        })
    };
    known.iter().filter_map(candidate).collect()
}

fn collect_recipient_search_fields(recipient_ids: &[Id]) -> Vec<Str> {
    let mut fields = Vec::new();
    for &id in recipient_ids {
        let Some(recipient) = users().get_user(id) else { continue };
        fields.push(recipient.username.clone());
        fields.extend(recipient.global_name.clone());
        fields.extend(relationships().get_relationship(id).and_then(|relationship| relationship.nickname.clone()));
    }
    fields
}

fn build_forward_group_dm_candidates() -> Vec<ForwardGroupDmCandidate> {
    let private = channels().get_private_channels();
    let groups = private.iter().filter(|channel| channel.kind == channel_types::GROUP_DM).map(|channel| ForwardGroupDmCandidate {
        id: channel.id,
        member_fields: collect_recipient_search_fields(&channel.recipient_ids),
        name: get_dm_display_name(channel),
    });
    let notes = users().current_user_id().and_then(|id| channels().get_channel(id));
    let notes = notes.filter(|channel| channel.kind == channel_types::DM_PERSONAL_NOTES);
    let notes = notes.map(|channel| ForwardGroupDmCandidate { id: channel.id, member_fields: Vec::new(), name: get_dm_display_name(&channel) });
    groups.chain(notes).collect()
}

pub fn is_forwardable_thread(thread: &Channel) -> bool {
    if !thread_guilds().is_active(thread.guild_id) || channel_threads().get_thread(thread.id).is_none() {
        return false;
    }
    !(thread.is_archived() && thread.is_locked()) && (thread_memberships().is_member(thread.id) || can_join_thread_channel(thread))
}

fn build_forward_channel_candidates(include_thread_only_channels: bool) -> Vec<ForwardChannelCandidate> {
    let candidate = |channel: &Channel| {
        let is_thread = channel.is_thread();
        let is_voice = is_guild_voice_like_channel_type(channel.kind);
        let is_wanted = if is_thread {
            is_forwardable_thread(channel)
        } else {
            is_voice
                || matches!(channel.kind, channel_types::GUILD_TEXT | channel_types::GUILD_ANNOUNCEMENT)
                || (include_thread_only_channels && channel.is_thread_only() && thread_guilds().is_active(channel.guild_id))
        };
        let needed = match (is_thread, is_voice) {
            (true, _) => Permissions::SEND_MESSAGES,
            (false, true) => Permissions::VIEW_CHANNEL | Permissions::CONNECT,
            (false, false) => Permissions::VIEW_CHANNEL,
        };
        is_wanted.then(|| ForwardChannelCandidate {
            id: channel.id,
            kind: if is_voice { ForwardChannelKind::Voice } else { ForwardChannelKind::Text },
            name: channel.name.clone().unwrap_or_default(),
            guild_name: channel.guild_id.and_then(|id| guilds().get_guild(id)).map(|guild| guild.name.clone()),
            parent_name: channel.parent_id.and_then(|id| channels().get_channel(id)).and_then(|parent| parent.name.clone()),
            can_access: permission().can(needed, channel),
            has_frecency: !is_thread && channel_frecency().score_for(channel.id) > 0.0,
        })
    };
    channels().all_channels().iter().filter_map(|channel| candidate(channel)).collect()
}

fn resolve_forward_frequent_item(id: Id) -> ForwardFrequentItem {
    use channel_types::*;
    let channel = channels().get_channel(id);
    let kind = if guilds().get_guild(id).is_some() {
        FrequentKind::Guild
    } else {
        match channel.as_ref().map(|channel| channel.kind) {
            Some(DM) => FrequentKind::Dm(channel.and_then(|channel| channel.recipient_ids.first().copied())),
            Some(GROUP_DM | DM_PERSONAL_NOTES) => FrequentKind::GroupDm,
            Some(GUILD_TEXT | GUILD_ANNOUNCEMENT) => FrequentKind::Text,
            Some(GUILD_VOICE | GUILD_STAGE_VOICE) => FrequentKind::Voice,
            _ => FrequentKind::Other,
        }
    };
    ForwardFrequentItem { id, kind, score: channel_frecency().score_for(id) }
}

fn build_forward_search_weights_from_stores() -> ForwardSearchWeights {
    let friends = relationships().get_relationships();
    let friends = friends.iter().filter(|relationship| relationship.kind == relationship_types::FRIEND).map(|friend| friend.user_id);
    let private = channels().get_private_channels();
    let dms = private.iter().filter(|channel| channel.kind == channel_types::DM).filter_map(|dm| dm.recipient_ids.first().copied());
    let frequent: Vec<_> = channel_frecency().frequent_ids().into_iter().map(resolve_forward_frequent_item).collect();
    build_forward_search_weights(dms, &frequent, friends)
}

/// `createForwardSearchCandidates`, to be read inside `use_computed`.
pub fn forward_search_candidates(include_thread_only_channels: bool) -> ForwardSearchCandidates {
    let known_guilds = guilds().get_guilds();
    ForwardSearchCandidates {
        weights: build_forward_search_weights_from_stores(),
        channels: build_forward_channel_candidates(include_thread_only_channels),
        group_dms: build_forward_group_dm_candidates(),
        guilds: known_guilds.iter().map(|guild| ForwardGuildCandidate { id: guild.id, name: guild.name.clone() }).collect(),
        users: build_forward_user_candidates(),
    }
}
