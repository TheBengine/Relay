// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/utils/DestinationSearchSources.ts

//! Everything the quick switcher and the forward window search in: read from the stores, which are followed.

use base::constants::channel_constants::channel_types;
use base::constants::user_constants::relationship_types;
use base::{tr, Id, Permissions, Str};
use rustc_hash::FxHashMap;
use state::channel::channel_utils::get_dm_display_name;
use state::search::forward_destination_search::*;
use state::threads::thread_action_rules::can_join_thread_channel;
use state::{
    channel_frecency, channel_threads, channels, guild_members, guilds, permission, relationships, thread_guilds,
    thread_memberships, users, Channel,
};

#[derive(Clone, Default, PartialEq)]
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

fn build_user_candidates() -> Vec<ForwardUserCandidate> {
    let mut nicknames = collect_guild_nicknames();
    let candidates = users().get_users().into_iter().filter_map(|user| {
        let relationship = relationships().get_relationship(user.id);
        let kind = relationship.as_ref().map(|relationship| relationship.kind);
        if kind == Some(relationship_types::BLOCKED) {
            return None;
        }
        Some(ForwardUserCandidate {
            friend_alias: relationship.filter(|_| kind == Some(relationship_types::FRIEND)).and_then(|friend| friend.nickname.clone()),
            global_name: user.global_name.clone(),
            id: user.id,
            nicknames: nicknames.remove(&user.id).unwrap_or_default(),
            username: if &*user.discriminator == "0" { user.username.clone() } else { user.tag() },
        })
    });
    candidates.collect()
}

fn collect_recipient_search_fields(recipient_ids: &[Id]) -> Vec<Str> {
    let mut fields = Vec::new();
    for id in recipient_ids {
        let Some(recipient) = users().get_user(*id) else { continue };
        fields.push(recipient.username.clone());
        fields.extend(recipient.global_name.clone());
        fields.extend(relationships().get_relationship(*id).and_then(|relationship| relationship.nickname.clone()));
    }
    fields
}

fn build_group_dm_candidates() -> Vec<ForwardGroupDmCandidate> {
    let groups = channels().get_private_channels();
    let groups = groups.iter().filter(|channel| channel.is_group_dm()).map(|channel| ForwardGroupDmCandidate {
        id: channel.id,
        member_fields: collect_recipient_search_fields(&channel.recipient_ids),
        name: get_dm_display_name(channel),
    });
    let mut candidates: Vec<_> = groups.collect();
    let notes = users().current_user_id().and_then(|id| channels().get_channel(id));
    if let Some(notes) = notes.filter(|channel| channel.is_personal_notes()) {
        candidates.push(ForwardGroupDmCandidate { id: notes.id, member_fields: Vec::new(), name: tr!("Personal notes") });
    }
    candidates
}

pub fn is_forwardable_thread(thread: &Channel) -> bool {
    if !thread_guilds().is_active(thread.guild_id) || channel_threads().get_thread(thread.id).is_none() {
        return false;
    }
    if thread.is_archived() && thread.is_locked() {
        return false;
    }
    thread_memberships().is_member(thread.id) || can_join_thread_channel(thread)
}

fn channel_candidate(channel: &Channel, include_thread_only_channels: bool) -> Option<ForwardChannelCandidate> {
    let is_voice = channel.is_voice_like();
    let (needs, has_frecency) = if channel.is_thread() {
        if !is_forwardable_thread(channel) {
            return None;
        }
        (Permissions::SEND_MESSAGES, false)
    } else {
        let is_forum = include_thread_only_channels && channel.is_thread_only() && thread_guilds().is_active(channel.guild_id);
        let is_text = matches!(channel.kind, channel_types::GUILD_TEXT | channel_types::GUILD_ANNOUNCEMENT);
        if !is_forum && !is_text && !is_voice {
            return None;
        }
        let needs = if is_voice { Permissions::VIEW_CHANNEL | Permissions::CONNECT } else { Permissions::VIEW_CHANNEL };
        (needs, channel_frecency().score_for(channel.id) > 0.0)
    };
    Some(ForwardChannelCandidate {
        can_access: permission().can(needs, channel),
        guild_name: channel.guild_id.and_then(|id| guilds().get_guild(id)).map(|guild| guild.name.clone()),
        has_frecency,
        id: channel.id,
        kind: if is_voice { ForwardChannelKind::Voice } else { ForwardChannelKind::Text },
        name: channel.name.clone().unwrap_or_default(),
        parent_name: channel.parent_id.and_then(|id| channels().get_channel(id)).and_then(|parent| parent.name.clone()),
    })
}

fn resolve_frequent_item(id: Id) -> ForwardFrequentItem {
    let score = channel_frecency().score_for(id);
    let channel = channels().get_channel(id);
    let kind = match channel.as_ref().map(|channel| channel.kind) {
        _ if guilds().get_guild(id).is_some() => FrequentKind::Guild,
        Some(channel_types::DM) => FrequentKind::Dm(channel.and_then(|channel| channel.recipient_ids.first().copied())),
        Some(channel_types::GROUP_DM | channel_types::DM_PERSONAL_NOTES) => FrequentKind::GroupDm,
        Some(channel_types::GUILD_TEXT | channel_types::GUILD_ANNOUNCEMENT) => FrequentKind::Text,
        Some(channel_types::GUILD_VOICE | channel_types::GUILD_STAGE_VOICE) => FrequentKind::Voice,
        _ => FrequentKind::Other,
    };
    ForwardFrequentItem { id, kind, score }
}

fn build_weights() -> ForwardSearchWeights {
    let friends = relationships().get_relationships();
    let friend_ids = friends.iter().filter(|friend| friend.kind == relationship_types::FRIEND).map(|friend| friend.user_id);
    let private = channels().get_private_channels();
    let dm_user_ids = private.iter().filter(|channel| channel.kind == channel_types::DM);
    let dm_user_ids = dm_user_ids.filter_map(|channel| channel.recipient_ids.first().copied());
    let frequent: Vec<_> = channel_frecency().frequent_ids().into_iter().map(resolve_frequent_item).collect();
    build_forward_search_weights(dm_user_ids, &frequent, friend_ids)
}

/// `createForwardSearchCandidates`; keep the answer in a `Computed` to follow it.
pub fn build_forward_search_candidates(include_thread_only_channels: bool) -> ForwardSearchCandidates {
    let known = channels().all_channels();
    let guild = |guild: std::rc::Rc<state::Guild>| ForwardGuildCandidate { id: guild.id, name: guild.name.clone() };
    ForwardSearchCandidates {
        weights: build_weights(),
        channels: known.iter().filter_map(|channel| channel_candidate(channel, include_thread_only_channels)).collect(),
        group_dms: build_group_dm_candidates(),
        guilds: guilds().get_guilds().into_iter().map(guild).collect(),
        users: build_user_candidates(),
    }
}
