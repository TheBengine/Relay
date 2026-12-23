// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/UseForwardDestinations.ts

use super::forward_default_destinations::{
    build_forward_default_destinations, dedupe_rows, resolve_forward_origin, toggle_forward_destination, ForwardDefaults,
    ForwardDestination, ForwardRow,
};
use super::forward_message_preview_content::{forwarded_attachments, forwarded_embeds};
use super::MediaSelection;
use crate::components::slowmode_indicator::format_slowmode_time;
use base::constants::channel_constants::channel_types;
use base::constants::guild_constants::{guild_nsfw_level, guild_operations};
use base::constants::limit_constants::CHANNEL_RATE_LIMIT_PER_USER_MAX;
use base::wire::Embed;
use base::{tr, Id, Permissions, Str};
use rustc_hash::FxHashSet;
use shared::destination_search_sources::{build_forward_search_candidates, is_forwardable_thread};
use state::channel::channel_utils::get_dm_display_name;
use state::user::locale_utils::get_formatting_locale;
use state::permissions::permission_utils::format_permission_label;
use state::search::forward_destination_query::{parse_forward_destination_query, ForwardResultType};
use state::search::forward_destination_search::{search_forward_destinations, ForwardSearch};
use state::search::search_text_matching::unicode_confusables;
use state::user::nickname_utils::{format_user_tag_for_streamer_mode, get_nickname, NameScope};
use state::{
    channel_frecency, channels, guild_members, guilds, permission, runtime_config, selected_channel, slowmode, users, Channel,
    Message, User,
};
use std::rc::Rc;
use view::prelude::*;
use view::Timer;

const SEARCH_LIMIT: usize = 20;
const SINGLE_TYPE_SEARCH_LIMIT: usize = 50;
/// The account that speaks for the server.
const FLUXERBOT_ID: Id = Id(0);

#[derive(Clone, Copy)]
struct MediaNeeds {
    has_age_restricted_media: bool,
    has_attachments: bool,
    has_embeds: bool,
}

#[derive(Clone)]
pub struct ForwardDestinationOption {
    pub channel: Option<Rc<Channel>>,
    pub user: Option<Rc<User>>,
    pub destination: ForwardDestination,
    pub detail: Option<Str>,
    pub disable_reason: Option<Str>,
    pub display_name: Str,
    pub slowmode_enabled: bool,
    pub slowmode_remaining_ms: f64,
}

impl ForwardDestinationOption {
    pub fn is_slowmode_active(&self) -> bool {
        self.slowmode_remaining_ms > 0.0
    }
}

pub struct ForwardDestinations {
    /// Of the newest choice that has a channel yet.
    pub composer_channel: Option<Rc<Channel>>,
    pub options: Vec<ForwardDestinationOption>,
    pub filter_text: State<Str>,
    pub selected: Vec<ForwardDestination>,
    pub selected_options: Vec<ForwardDestinationOption>,
    pub toggle: Callback<ForwardDestination>,
}

fn find_direct_message_channel(user_id: Id) -> Option<Rc<Channel>> {
    let private = channels().get_private_channels();
    private.iter().find(|channel| channel.kind == channel_types::DM && channel.recipient_ids.contains(&user_id)).cloned()
}

fn resolve_channel_row(id: Id) -> Option<ForwardRow> {
    use ForwardResultType::*;
    let channel = channels().get_channel(id)?;
    let row = |kind| Some(ForwardRow { id, kind });
    if channel.is_thread() {
        return row(TextChannel).filter(|_| is_forwardable_thread(&channel));
    }
    match channel.kind {
        channel_types::DM => {
            let recipient = *channel.recipient_ids.first()?;
            users().get_user(recipient).map(|_| ForwardRow { id: recipient, kind: User })
        }
        channel_types::GROUP_DM | channel_types::DM_PERSONAL_NOTES => row(GroupDm),
        channel_types::GUILD_VOICE | channel_types::GUILD_STAGE_VOICE => row(VoiceChannel),
        channel_types::GUILD_TEXT | channel_types::GUILD_ANNOUNCEMENT => row(TextChannel),
        _ => None,
    }
}

fn resolve_destination_row(destination: ForwardDestination) -> Option<ForwardRow> {
    match destination {
        ForwardDestination::Channel(id) => resolve_channel_row(id),
        ForwardDestination::User(id) => users().get_user(id).map(|_| ForwardRow { id, kind: ForwardResultType::User }),
    }
}

fn is_row_valid(row: ForwardRow) -> bool {
    match row.kind {
        ForwardResultType::User => {
            row.id != FLUXERBOT_ID
                && (!runtime_config().direct_messages_disabled() || find_direct_message_channel(row.id).is_some())
        }
        ForwardResultType::GroupDm => true,
        ForwardResultType::TextChannel | ForwardResultType::VoiceChannel => {
            channels().get_channel(row.id).is_some_and(|channel| {
                permission().can(Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES, &*channel)
                    && !guild_members().is_user_timed_out(channel.guild_id, users().current_user_id())
            })
        }
    }
}

fn resolve_media_needs(message: &Message, selection: &MediaSelection) -> MediaNeeds {
    let attachments = forwarded_attachments(message, selection);
    let embeds = forwarded_embeds(message, selection);
    let is_restricted = |embed: &Embed| {
        let children = embed.children.value();
        embed.nsfw.or(false) || children.is_some_and(|children| children.iter().any(|child| child.nsfw.or(false)))
    };
    MediaNeeds {
        has_age_restricted_media: attachments.iter().any(|attachment| attachment.nsfw.or(false)) || embeds.iter().any(is_restricted),
        has_attachments: !attachments.is_empty(),
        has_embeds: !embeds.is_empty(),
    }
}

fn age_restricted_reason(channel: Option<&Channel>, needs: MediaNeeds) -> Option<Str> {
    let may_receive = |channel: &Channel| {
        channel.kind == channel_types::DM_PERSONAL_NOTES
            || channel.nsfw
            || channel.guild_id.and_then(|id| guilds().get_guild(id)).is_some_and(|guild| {
                guild.nsfw_level() == guild_nsfw_level::AGE_RESTRICTED
            })
    };
    (needs.has_age_restricted_media && !channel.is_some_and(may_receive))
        .then(|| tr!("This message can only be forwarded to mature channels"))
}

fn is_slowmode_enforced(channel: &Channel) -> bool {
    (1..=CHANNEL_RATE_LIMIT_PER_USER_MAX).contains(&channel.rate_limit_per_user)
        && !permission().can(Permissions::BYPASS_SLOWMODE, channel)
}

fn guild_channel_reason(channel: &Channel, remaining_ms: f64, needs: MediaNeeds) -> Option<Str> {
    if let Some(reason) = age_restricted_reason(Some(channel), needs) {
        return Some(reason);
    }
    let guild = channel.guild_id.and_then(|id| guilds().get_guild(id));
    if guild.is_some_and(|guild| guild.disabled_operations & guild_operations::SEND_MESSAGE != 0) {
        return Some(tr!("Sending messages is disabled in this community"));
    }
    if needs.has_attachments && !permission().can(Permissions::ATTACH_FILES, channel) {
        let label = format_permission_label(Permissions::ATTACH_FILES, false);
        return Some(tr!(
            "You need the \"{attachFilesPermissionLabel}\" permission to attach files in this channel",
            attachFilesPermissionLabel = label
        ));
    }
    if needs.has_embeds && !permission().can(Permissions::EMBED_LINKS, channel) {
        let label = format_permission_label(Permissions::EMBED_LINKS, false);
        return Some(tr!(
            "You need the \"{embedLinksPermissionLabel}\" permission to embed links in this channel",
            embedLinksPermissionLabel = label
        ));
    }
    (remaining_ms > 0.0)
        .then(|| tr!("Slowmode · wait {remaining}", remaining = format_slowmode_time(remaining_ms, &get_formatting_locale())))
}

fn guild_channel_detail(channel: &Channel) -> Option<Str> {
    let guild = channel.guild_id.and_then(|id| guilds().get_guild(id)).map(|guild| guild.name.clone());
    let category = channel.parent_id.and_then(|id| channels().get_channel(id)).and_then(|category| category.name.clone());
    let parts: Vec<Str> = [guild, category].into_iter().flatten().filter(|part| !part.is_empty()).collect();
    (!parts.is_empty()).then(|| parts.join(" • ").into())
}

fn group_dm_detail(channel: &Channel) -> Option<Str> {
    if channel.kind != channel_types::GROUP_DM || channel.name.as_deref().is_none_or(|name| name.trim().is_empty()) {
        return None;
    }
    let members = channel.recipient_ids.iter().filter_map(|id| users().get_user(*id));
    let names: Vec<Str> = members.map(|user| get_nickname(&user, NameScope::NoGuild, Some(channel.id))).collect();
    (!names.is_empty()).then(|| names.join(", ").into())
}

fn resolve_option(destination: ForwardDestination, needs: MediaNeeds) -> Option<ForwardDestinationOption> {
    let id = match destination {
        ForwardDestination::Channel(id) => id,
        ForwardDestination::User(id) => {
            let user = users().get_user(id)?;
            return Some(ForwardDestinationOption {
                channel: None,
                destination,
                detail: Some(format_user_tag_for_streamer_mode(&user)),
                disable_reason: age_restricted_reason(find_direct_message_channel(id).as_deref(), needs),
                display_name: get_nickname(&user, NameScope::NoGuild, None),
                slowmode_enabled: false,
                slowmode_remaining_ms: 0.0,
                user: Some(user),
            });
        }
    };
    let channel = channels().get_channel(id)?;
    if channel.guild_id.is_none() {
        return Some(ForwardDestinationOption {
            destination,
            detail: group_dm_detail(&channel),
            disable_reason: age_restricted_reason(Some(&channel), needs),
            display_name: get_dm_display_name(&channel),
            slowmode_enabled: false,
            slowmode_remaining_ms: 0.0,
            user: None,
            channel: Some(channel),
        });
    }
    let slowmode_enabled = is_slowmode_enforced(&channel);
    let remaining = if slowmode_enabled { slowmode().get_slowmode_remaining(id, channel.rate_limit_per_user) } else { 0.0 };
    let name = channel.name.clone().filter(|name| !name.is_empty());
    Some(ForwardDestinationOption {
        destination,
        detail: guild_channel_detail(&channel),
        disable_reason: guild_channel_reason(&channel, remaining, needs),
        display_name: name.unwrap_or_else(|| tr!("Channel {id}", id = id.to_string())),
        slowmode_enabled,
        slowmode_remaining_ms: remaining,
        user: None,
        channel: Some(channel),
    })
}

fn resolve_composer_channel(selected: &[ForwardDestination]) -> Option<Rc<Channel>> {
    selected.iter().find_map(|destination| match destination {
        ForwardDestination::User(id) => find_direct_message_channel(*id),
        ForwardDestination::Channel(id) => channels().get_channel(*id),
    })
}

fn default_destinations(message: &Message, mode: Option<ForwardResultType>, pinned: &[ForwardDestination], selected: &[ForwardDestination]) -> Vec<ForwardDestination> {
    let mut history: Vec<Id> = Vec::new();
    for visit in selected_channel().sorted_recent_visits() {
        if !history.contains(&visit.channel_id) {
            history.push(visit.channel_id);
        }
    }
    let origin = channels().get_channel(message.channel_id);
    build_forward_default_destinations(ForwardDefaults {
        pinned: pinned.iter().map(|destination| resolve_destination_row(*destination)).collect(),
        history: history.into_iter().map(resolve_channel_row).collect(),
        frequent: channel_frecency().frequent_ids().into_iter().map(resolve_channel_row).collect(),
        accepts: &is_row_valid,
        mode,
        origin: resolve_forward_origin(message.channel_id, origin.as_deref()),
        selected,
    })
}

pub fn use_forward_destinations(message: &Rc<Message>, selection: &MediaSelection) -> ForwardDestinations {
    let filter_text = use_state(Str::default);
    let selected = use_state(Vec::<ForwardDestination>::new);
    // What was chosen when the text last changed.
    let sticky = use_ref(|| (None::<String>, Vec::<ForwardDestination>::new()));
    let needs = resolve_media_needs(message, selection);
    let query = parse_forward_destination_query(&filter_text.get());
    let engine_query = if query.query.trim().is_empty() { String::new() } else { query.query.clone() };
    let chosen = selected.get();
    if sticky.with(|sticky| sticky.0.as_ref() != Some(&engine_query)) {
        sticky.set((Some(engine_query.clone()), chosen.clone()));
    }
    let is_searching = !engine_query.is_empty();
    let candidates = use_computed(is_searching, move || is_searching.then(|| Rc::new(build_forward_search_candidates(false))));
    let current_user = users().current_user_id();
    let found = use_memo((candidates.clone(), current_user, engine_query.clone(), query.kinds), || {
        let Some(candidates) = &candidates else { return Rc::default() };
        let excluded_ids: FxHashSet<Id> = current_user.into_iter().collect();
        let limit = if query.kinds.len() == 1 { SINGLE_TYPE_SEARCH_LIMIT } else { SEARCH_LIMIT };
        let results = search_forward_destinations(&ForwardSearch {
            query: &engine_query,
            kinds: query.kinds,
            users: &candidates.users,
            group_dms: &candidates.group_dms,
            channels: &candidates.channels,
            excluded_ids: &excluded_ids,
            weights: &candidates.weights,
            confusables: unicode_confusables(),
            limit,
        });
        Rc::<[ForwardRow]>::from_iter(results.into_iter().map(|result| ForwardRow { id: result.id, kind: result.kind }))
    });
    let destinations = if is_searching {
        dedupe_rows(found.iter().copied().filter(|row| is_row_valid(*row)), None)
    } else {
        default_destinations(message, query.mode, &sticky.with(|sticky| sticky.1.clone()), &chosen)
    };
    let resolve = |all: &[ForwardDestination]| -> Vec<_> { all.iter().filter_map(|one| resolve_option(*one, needs)).collect() };
    let options = resolve(&destinations);
    let selected_options = resolve(&chosen);
    let second = use_state(|| 0u32);
    second.get();
    let is_waiting = options.iter().chain(&selected_options).any(ForwardDestinationOption::is_slowmode_active);
    use_effect(is_waiting, move || {
        is_waiting.then(|| Timer::every(1000, move || second.update(|second| *second = second.wrapping_add(1))))
    });
    let toggle = move |destination: ForwardDestination| {
        let was = rx::untracked(|| selected.get());
        let Some(next) = toggle_forward_destination(&was, destination) else { return };
        if next.len() > was.len() {
            filter_text.set(Str::default());
        }
        selected.set(next);
    };
    ForwardDestinations {
        composer_channel: resolve_composer_channel(&chosen),
        options,
        filter_text,
        selected: chosen,
        selected_options,
        toggle: Callback::new(toggle),
    }
}
