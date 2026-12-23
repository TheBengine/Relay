// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/UseForwardDestinations.ts

use super::forward_default_destinations::{
    build_forward_default_destinations, dedupe_rows, resolve_forward_origin, BuildForwardDefaultDestinations, ForwardDestination,
    ForwardRowIdentity,
};
use super::forward_destination_selection::toggle_forward_destination;
use super::forward_message_preview_content::ForwardedParts;
use super::ForwardMediaSelection;
use base::constants::app_constants::FLUXERBOT_ID;
use base::constants::channel_constants::channel_types;
use base::constants::guild_constants::{guild_nsfw_level, guild_operations};
use base::constants::limit_constants::CHANNEL_RATE_LIMIT_PER_USER_MAX;
use base::wire::Embed;
use base::{tr, Id, Permissions};
use shared::slowmode_time::format_slowmode_time;
use state::channel::channel_utils::get_dm_display_name;
use state::permissions::permission_utils::format_permission_label;
use state::search::destination_search_sources::{forward_search_candidates, is_forwardable_thread};
use state::search::forward_destination_query::{parse_forward_destination_query, ForwardResultType};
use state::search::forward_destination_search::{search_forward_destinations, ForwardSearch};
use state::search::search_text_matching::unicode_confusables;
use state::user::locale_utils::get_formatting_locale;
use state::user::nickname_utils::{format_user_tag_for_streamer_mode, get_nickname, NameScope};
use state::{
    channel_frecency, channels, guild_members, guilds, permission, runtime_config, selected_channel, slowmode, users, Channel, Guild, Message,
    User,
};
use std::rc::Rc;
use view::prelude::*;

const SEARCH_LIMIT: usize = 20;
const SINGLE_TYPE_SEARCH_LIMIT: usize = 50;

#[derive(Clone, Copy)]
struct ForwardMediaNeeds {
    has_age_restricted_media: bool,
    has_attachments: bool,
    has_embeds: bool,
}

#[derive(Clone, PartialEq)]
pub struct ForwardDestinationOption {
    pub channel: Option<Rc<Channel>>,
    pub destination: ForwardDestination,
    pub detail: Option<Str>,
    pub disable_reason: Option<Str>,
    pub display_name: Str,
    pub slowmode_enabled: bool,
    /// Milliseconds.
    pub slowmode_remaining: f64,
    pub user: Option<Rc<User>>,
}

pub struct ForwardDestinations {
    /// Of the first chosen place that has one: whom the comment can mention.
    pub composer_channel: Option<Rc<Channel>>,
    pub options: Vec<ForwardDestinationOption>,
    pub filter_text: State<Str>,
    pub selected: State<Vec<ForwardDestination>>,
    pub selected_options: Vec<ForwardDestinationOption>,
}
impl ForwardDestinations {
    pub fn toggle(filter_text: State<Str>, selected: State<Vec<ForwardDestination>>, destination: ForwardDestination) {
        let Some(next) = selected.with(|selected| toggle_forward_destination(selected, destination)) else { return };
        if next.contains(&destination) {
            filter_text.set("".into());
        }
        selected.set(next);
    }
}

fn find_direct_message_channel(user_id: Id) -> Option<Rc<Channel>> {
    let private = channels().get_private_channels();
    private.iter().find(|channel| channel.kind == channel_types::DM && channel.recipient_ids.contains(&user_id)).cloned()
}

fn resolve_forward_channel_row(channel_id: Id) -> Option<ForwardRowIdentity> {
    use channel_types::*;
    let channel = channels().get_channel(channel_id)?;
    let kind = match channel.kind {
        _ if channel.is_thread() => is_forwardable_thread(&channel).then_some(ForwardResultType::TextChannel)?,
        DM => {
            let recipient = *channel.recipient_ids.first()?;
            users().get_user(recipient)?;
            return Some(ForwardRowIdentity { id: recipient, kind: ForwardResultType::User });
        }
        GROUP_DM | DM_PERSONAL_NOTES => ForwardResultType::GroupDm,
        GUILD_VOICE | GUILD_STAGE_VOICE => ForwardResultType::VoiceChannel,
        GUILD_TEXT | GUILD_ANNOUNCEMENT => ForwardResultType::TextChannel,
        _ => return None,
    };
    Some(ForwardRowIdentity { id: channel.id, kind })
}

fn resolve_forward_destination_row(destination: ForwardDestination) -> Option<ForwardRowIdentity> {
    match destination {
        ForwardDestination::Channel(id) => resolve_forward_channel_row(id),
        ForwardDestination::User(id) => users().get_user(id).map(|_| ForwardRowIdentity { id, kind: ForwardResultType::User }),
    }
}

fn is_forward_row_valid(row: ForwardRowIdentity) -> bool {
    match row.kind {
        ForwardResultType::User => {
            row.id.to_string() != FLUXERBOT_ID && (!runtime_config().direct_messages_disabled() || find_direct_message_channel(row.id).is_some())
        }
        ForwardResultType::GroupDm => true,
        ForwardResultType::TextChannel | ForwardResultType::VoiceChannel => channels().get_channel(row.id).is_some_and(|channel| {
            permission().can(Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES, &channel)
                && !guild_members().is_user_timed_out(channel.guild_id, users().current_user_id())
        }),
    }
}

fn is_age_restricted_embed(embed: &Embed) -> bool {
    embed.nsfw.or(false) || embed.children.value().is_some_and(|children| children.iter().any(|child| child.nsfw.or(false)))
}

fn resolve_forward_media_needs(message: &Message, selection: &ForwardMediaSelection) -> ForwardMediaNeeds {
    let parts = ForwardedParts::of(message);
    let (attachments, embeds) = (parts.selected_attachments(selection), parts.selected_embeds(selection));
    ForwardMediaNeeds {
        has_age_restricted_media: attachments.iter().any(|attachment| attachment.nsfw.or(false))
            || embeds.iter().any(|embed| is_age_restricted_embed(embed)),
        has_attachments: !attachments.is_empty(),
        has_embeds: !embeds.is_empty(),
    }
}

fn can_receive_age_restricted_media(channel: &Channel) -> bool {
    let guild = channel.guild_id.and_then(|id| guilds().get_guild(id));
    channel.kind == channel_types::DM_PERSONAL_NOTES
        || channel.nsfw
        || guild.is_some_and(|guild| guild.nsfw_level() == guild_nsfw_level::AGE_RESTRICTED)
}

fn resolve_age_restricted_disable_reason(channel: Option<&Channel>, needs: ForwardMediaNeeds) -> Option<Str> {
    let refuses = needs.has_age_restricted_media && !channel.is_some_and(can_receive_age_restricted_media);
    refuses.then(|| tr!("This message can only be forwarded to mature channels"))
}

fn is_slowmode_enforced(channel: &Channel) -> bool {
    (1..=CHANNEL_RATE_LIMIT_PER_USER_MAX as u32).contains(&channel.rate_limit_per_user) && !permission().can(Permissions::BYPASS_SLOWMODE, channel)
}

fn format_guild_channel_detail(guild: Option<&Guild>, channel: &Channel) -> Option<Str> {
    let category = channel.parent_id.and_then(|id| channels().get_channel(id)).and_then(|parent| parent.name.clone());
    let parts: Vec<Str> = guild.map(|guild| guild.name.clone()).into_iter().chain(category).filter(|part| !part.is_empty()).collect();
    (!parts.is_empty()).then(|| parts.iter().map(|part| part.as_str()).collect::<Vec<_>>().join(" • ").into())
}

/// Who is in a group that has a name of its own.
fn format_group_dm_detail(channel: &Channel) -> Option<Str> {
    if channel.kind != channel_types::GROUP_DM || channel.name.as_ref().is_none_or(|name| name.trim().is_empty()) {
        return None;
    }
    let people = channel.recipient_ids.iter().filter_map(|id| users().get_user(*id));
    let names: Vec<Str> = people.map(|person| get_nickname(&person, NameScope::NoGuild, Some(channel.id))).collect();
    (!names.is_empty()).then(|| names.iter().map(|name| name.as_str()).collect::<Vec<_>>().join(", ").into())
}

fn resolve_guild_channel_disable_reason(channel: &Channel, guild: Option<&Guild>, remaining: f64, needs: ForwardMediaNeeds) -> Option<Str> {
    if let Some(reason) = resolve_age_restricted_disable_reason(Some(channel), needs) {
        return Some(reason);
    }
    if guild.is_some_and(|guild| guild.disabled_operations & guild_operations::SEND_MESSAGE != 0) {
        return Some(tr!("Sending messages is disabled in this community"));
    }
    if needs.has_attachments && !permission().can(Permissions::ATTACH_FILES, channel) {
        let label = format_permission_label(Permissions::ATTACH_FILES, false);
        return Some(tr!("You need the \"{attachFilesPermissionLabel}\" permission to attach files in this channel", attachFilesPermissionLabel = label));
    }
    if needs.has_embeds && !permission().can(Permissions::EMBED_LINKS, channel) {
        let label = format_permission_label(Permissions::EMBED_LINKS, false);
        return Some(tr!("You need the \"{embedLinksPermissionLabel}\" permission to embed links in this channel", embedLinksPermissionLabel = label));
    }
    (remaining > 0.0).then(|| tr!("Slowmode · wait {remaining}", remaining = format_slowmode_time(remaining, &get_formatting_locale())))
}

fn resolve_forward_destination_option(destination: ForwardDestination, needs: ForwardMediaNeeds) -> Option<ForwardDestinationOption> {
    let id = match destination {
        ForwardDestination::User(id) => {
            let user = users().get_user(id)?;
            return Some(ForwardDestinationOption {
                channel: None,
                destination,
                detail: Some(format_user_tag_for_streamer_mode(&user)),
                disable_reason: resolve_age_restricted_disable_reason(find_direct_message_channel(id).as_deref(), needs),
                display_name: get_nickname(&user, NameScope::NoGuild, None),
                slowmode_enabled: false,
                slowmode_remaining: 0.0,
                user: Some(user),
            });
        }
        ForwardDestination::Channel(id) => id,
    };
    let channel = channels().get_channel(id)?;
    let Some(guild_id) = channel.guild_id else {
        return Some(ForwardDestinationOption {
            destination,
            detail: format_group_dm_detail(&channel),
            disable_reason: resolve_age_restricted_disable_reason(Some(&channel), needs),
            display_name: get_dm_display_name(&channel),
            slowmode_enabled: false,
            slowmode_remaining: 0.0,
            user: None,
            channel: Some(channel),
        });
    };
    let guild = guilds().get_guild(guild_id);
    let slowmode_enabled = is_slowmode_enforced(&channel);
    let remaining = if slowmode_enabled { slowmode().get_slowmode_remaining(channel.id, channel.rate_limit_per_user) } else { 0.0 };
    Some(ForwardDestinationOption {
        destination,
        detail: format_guild_channel_detail(guild.as_deref(), &channel),
        disable_reason: resolve_guild_channel_disable_reason(&channel, guild.as_deref(), remaining, needs),
        display_name: channel.name.clone().filter(|name| !name.is_empty()).unwrap_or_else(|| tr!("Channel {id}", id = channel.id.to_string())),
        slowmode_enabled,
        slowmode_remaining: remaining,
        user: None,
        channel: Some(channel),
    })
}

fn resolve_forward_destination_options(destinations: &[ForwardDestination], needs: ForwardMediaNeeds) -> Vec<ForwardDestinationOption> {
    destinations.iter().filter_map(|destination| resolve_forward_destination_option(*destination, needs)).collect()
}

fn resolve_forward_composer_channel(selected: &[ForwardDestination]) -> Option<Rc<Channel>> {
    selected.iter().find_map(|destination| match *destination {
        ForwardDestination::User(id) => find_direct_message_channel(id),
        ForwardDestination::Channel(id) => channels().get_channel(id),
    })
}

fn recent_channel_ids() -> Vec<Id> {
    let mut history = Vec::new();
    for visit in selected_channel().sorted_recent_visits() {
        if !history.contains(&visit.channel_id) {
            history.push(visit.channel_id);
        }
    }
    history
}

pub fn use_forward_destinations(message: &Rc<Message>, selection: &ForwardMediaSelection) -> ForwardDestinations {
    let filter_text = use_state(Str::default);
    let selected = use_state(Vec::<ForwardDestination>::new);
    let needs = use_memo((message.clone(), selection.clone()), || resolve_forward_media_needs(message, selection));
    let query = parse_forward_destination_query(&filter_text.get());
    let engine_query = if query.query.trim().is_empty() { String::new() } else { query.query };
    // Those chosen come first from the next search on, so that nothing moves under the pointer.
    let pinned = use_memo(engine_query.clone(), || selected.get());
    let is_searching = !engine_query.is_empty();
    let candidates = use_computed(is_searching, move || is_searching.then(|| Rc::new(forward_search_candidates(false))));
    let current_user_id = users().current_user_id();
    let results = use_memo((candidates.clone(), current_user_id, engine_query.clone(), query.kinds), || {
        candidates.as_ref().map(|candidates| {
            search_forward_destinations(&ForwardSearch {
                query: &engine_query,
                kinds: query.kinds,
                users: &candidates.users,
                group_dms: &candidates.group_dms,
                channels: &candidates.channels,
                excluded_ids: &current_user_id.into_iter().collect(),
                weights: &candidates.weights,
                confusables: unicode_confusables(),
                limit: if query.kinds.len() == 1 { SINGLE_TYPE_SEARCH_LIMIT } else { SEARCH_LIMIT },
            })
        })
    });
    let chosen = selected.get();
    let destinations = match results {
        Some(results) => {
            let rows = results.iter().map(|result| ForwardRowIdentity { id: result.id, kind: result.kind });
            dedupe_rows(rows.filter(|row| is_forward_row_valid(*row)), None)
        }
        None => build_forward_default_destinations(BuildForwardDefaultDestinations {
            frequent_ids: channel_frecency().frequent_ids(),
            history: recent_channel_ids(),
            accepts: &is_forward_row_valid,
            mode: query.mode,
            origin: resolve_forward_origin(message.channel_id, channels().get_channel(message.channel_id).as_deref()),
            pinned: &pinned,
            resolve_channel: &resolve_forward_channel_row,
            resolve_destination: &resolve_forward_destination_row,
            selected: &chosen,
        }),
    };
    let options = resolve_forward_destination_options(&destinations, needs);
    let selected_options = resolve_forward_destination_options(&chosen, needs);
    let waits = options.iter().chain(&selected_options).any(|option| option.slowmode_remaining > 0.0);
    let seconds = use_state(|| 0u32);
    let _ = seconds.get();
    use_effect(waits, move || waits.then(|| Timer::every(1000, move || seconds.update(|second| *second += 1))));
    ForwardDestinations { composer_channel: resolve_forward_composer_channel(&chosen), options, filter_text, selected, selected_options }
}
