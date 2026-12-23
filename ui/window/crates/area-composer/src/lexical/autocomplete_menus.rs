// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/useLexicalAutocomplete.ts: what stands in the menus

use crate::components::autocomplete_types::{AutocompleteOption, AutocompleteType};
use crate::hooks::use_commands::{filter_commands_by_query, get_commands, Command, CommandKind};
use crate::utils::autocomplete_option_builders::{
    build_command_arg_options, build_emoji_autocomplete_options, build_emoji_reaction_options, can_view_channel,
    filter_dm_users, filter_guild_members, parse_mention_query, search_memes, MENTION_RESULT_LIMIT, SPECIAL_MENTIONS,
};
use crate::utils::typed_emoji_shortcode_utils::create_composer_emoji_payload;
use base::{texts, tr, Id, Str};
use editor::composer::autocomplete_trigger_policy::TriggerType;
use editor::composer::composer_insert_payload::ComposerInsertPayload;
use editor::composer::guild_navigation_mentions::create_roles_navigation_payload;
use editor::composer::slash_command_utils::AutocompleteTrigger;
use editor::composer::slash_slot_autocomplete_query::{normalize_slot_autocomplete_query, SlashSlotAutocompleteContext};
use editor::composer::slash_slot_validation::SlashSlotType;
use editor::composer::slash_slots::SlashOptionalContext;
use editor::composer::special_mentions::create_special_mention_payload;
use editor::composer::textarea_segment_manager::MentionSegmentType;
use state::expressions::expression_permission_utils::filter_stickers_for_autocomplete;
use state::expressions::gif_commands::Gif;
use state::expressions::guild_sticker::GuildSticker;
use state::guild::guild_role::GuildRole;
use state::guild::self_assignable_roles::should_show_self_assignable_roles_entry;
use state::member::guild_member::GuildMember;
use state::search::match_sorter::{match_sorter, rankings};
use state::threads::channel_threads::channel_threads;
use state::threads::thread_guilds::thread_guilds;
use state::user::nickname_utils::format_user_tag_for_streamer_mode;
use state::{
    channels, emoji_sticker, favorite_memes, guild_members, guilds, mention_frecency, messaging_messages, permission,
    sticker_picker, Channel, User,
};
use std::collections::HashSet;
use std::rc::Rc;

type Options = Vec<AutocompleteOption>;

pub struct Asked<'a> {
    pub channel: Option<&'a Channel>,
    pub trigger: &'a AutocompleteTrigger,
    pub members: &'a [Rc<GuildMember>],
    pub gifs: &'a [Rc<Gif>],
    pub with_media: bool,
    pub can_mention_everyone: bool,
    pub special_mentions_allowed: bool,
}

/// Those who spoke last, for an `@` alone.
fn recent_speakers(channel: &Channel, guild_id: Id) -> Options {
    let Some(messages) = messaging_messages().get_cached_messages(channel.id) else { return Vec::new() };
    let mut seen = HashSet::new();
    let authors = messages.messages().iter().rev().filter(|message| message.webhook_id.is_none()).map(|message| message.author.id);
    let members = authors.filter(|author| seen.insert(*author)).filter_map(|author| guild_members().get_member(guild_id, author));
    members.take(MENTION_RESULT_LIMIT).map(AutocompleteOption::Member).collect()
}

fn mention_options(asked: &Asked<'_>, channel: &Channel) -> Options {
    let matched = asked.trigger.matched_text.text();
    let query = parse_mention_query(&matched);
    let Some(guild_id) = channel.guild_id else {
        let mut options = filter_dm_users(channel, &query);
        if asked.special_mentions_allowed {
            options.extend(SPECIAL_MENTIONS.map(AutocompleteOption::SpecialMention));
        }
        return options;
    };
    let wanted = query.username_query.trim();
    let mut options = if matched.is_empty() { recent_speakers(channel, guild_id) } else { Vec::new() };
    if options.is_empty() {
        options = filter_guild_members(asked.members, &query, |user| can_view_channel(channel, user));
    }
    if asked.special_mentions_allowed {
        let lowered = wanted.to_lowercase();
        let special = SPECIAL_MENTIONS.into_iter().filter(|kind| kind.as_str()[1..].contains(&lowered));
        options.extend(special.map(AutocompleteOption::SpecialMention));
    }
    let mut roles = guilds().get_guild_roles(guild_id, false);
    roles.retain(|role| asked.can_mention_everyone || role.mentionable);
    options.extend(best_roles(roles, wanted, rankings::CONTAINS));
    options
}

fn best_roles(roles: Vec<Rc<GuildRole>>, query: &str, threshold: f64) -> impl Iterator<Item = AutocompleteOption> {
    let mut roles = if query.is_empty() { roles } else { match_sorter(&roles, query, threshold, |role| vec![vec![role.name.clone()]]) };
    roles.sort_by_key(|role| std::cmp::Reverse(role.position));
    roles.into_iter().take(MENTION_RESULT_LIMIT).map(AutocompleteOption::Role)
}

fn best_channels(channels: &[Rc<Channel>], query: &str, limit: usize) -> Options {
    let mut found = match_sorter(channels, query, rankings::MATCHES, |channel| vec![channel.name.iter().cloned().collect()]);
    found.retain(|channel| !channel.is_guild_category());
    found.sort_by_key(|channel| if channel.is_thread() { i32::MAX } else { channel.position.unwrap_or(0) });
    found.into_iter().take(limit).map(AutocompleteOption::Channel).collect()
}

/// The page of roles people give themselves, where a community has one.
fn roles_navigation(guild_id: Option<Id>, query: &str) -> Option<AutocompleteOption> {
    let guild = guilds().get_guild(guild_id?)?;
    if !should_show_self_assignable_roles_entry(&guild) {
        return None;
    }
    let label = tr!(texts::ROLES);
    let fits = match_sorter(std::slice::from_ref(&label), query, rankings::MATCHES, |label| vec![vec![label.clone()]]);
    (!fits.is_empty()).then_some(AutocompleteOption::RolesNavigation(label))
}

fn channel_options(channel: &Channel, query: &str) -> Options {
    let mut channels = channel.guild_id.map(|guild| channels().get_guild_channels(guild).to_vec()).unwrap_or_default();
    if let Some(guild) = channel.guild_id.filter(|guild| thread_guilds().is_active(*guild)) {
        channels.extend(channel_threads().get_guild_threads(guild).into_iter().filter(|thread| !thread.is_archived()));
    }
    let roles = roles_navigation(channel.guild_id, query);
    let mut options = best_channels(&channels, query, MENTION_RESULT_LIMIT - usize::from(roles.is_some()));
    options.extend(roles);
    options
}

fn can_use_command(command: &Command, channel: Option<&Channel>) -> bool {
    let CommandKind::Action { permission: wanted, requires_guild, .. } = &command.kind else { return true };
    channel.is_some_and(|channel| {
        (!requires_guild || channel.guild_id.is_some()) && wanted.is_none_or(|wanted| permission().can(wanted, channel))
    })
}

fn sticker_options(channel: Option<&Channel>, query: &str) -> Options {
    let usable = filter_stickers_for_autocomplete(&emoji_sticker().search_with_channel(channel, query), channel);
    let mut found: Vec<Rc<GuildSticker>> = Vec::new();
    if query.is_empty() {
        found = sticker_picker().get_frecent_stickers(&usable, Some(MENTION_RESULT_LIMIT));
    }
    let others: Vec<_> = usable.into_iter().filter(|sticker| !found.iter().any(|known| known.id == sticker.id)).collect();
    found.extend(others);
    found.into_iter().take(MENTION_RESULT_LIMIT).map(AutocompleteOption::Sticker).collect()
}

/// The suggestions for the word before the caret.
pub fn base_options(asked: &Asked<'_>) -> (AutocompleteType, Options) {
    let (trigger, channel) = (asked.trigger, asked.channel);
    let matched = trigger.matched_text.text();
    let query = matched.trim();
    match trigger.trigger_type {
        TriggerType::CommandArgMention | TriggerType::CommandArg => {
            let command = trigger.groups.get(2).map(|name| name.text()).unwrap_or_default();
            let options = channel.map(|channel| build_command_arg_options(channel, &command, &matched, asked.members));
            (AutocompleteType::Mention, options.unwrap_or_default())
        }
        TriggerType::Mention => (AutocompleteType::Mention, channel.map(|channel| mention_options(asked, channel)).unwrap_or_default()),
        TriggerType::Channel => {
            (AutocompleteType::Channel, channel.map(|channel| channel_options(channel, &matched)).unwrap_or_default())
        }
        TriggerType::EmojiReaction => (AutocompleteType::Emoji, build_emoji_reaction_options(channel, &matched)),
        TriggerType::Emoji => (AutocompleteType::Emoji, build_emoji_autocomplete_options(channel, &matched, asked.with_media)),
        TriggerType::Command => {
            let commands = filter_commands_by_query(get_commands(), &matched);
            let usable = commands.into_iter().filter(|command| can_use_command(command, channel));
            (AutocompleteType::Command, usable.map(AutocompleteOption::Command).collect())
        }
        TriggerType::Meme => {
            let memes = if query.is_empty() { favorite_memes().memes().to_vec() } else { search_memes(query) };
            (AutocompleteType::Meme, memes.into_iter().take(MENTION_RESULT_LIMIT).map(AutocompleteOption::Meme).collect())
        }
        TriggerType::Gif => {
            let gifs = if query.is_empty() { &[] } else { asked.gifs };
            (AutocompleteType::Gif, gifs.iter().take(MENTION_RESULT_LIMIT).cloned().map(AutocompleteOption::Gif).collect())
        }
        TriggerType::Sticker => (AutocompleteType::Sticker, sticker_options(channel, query)),
    }
}

pub fn slot_type(slot: &SlashSlotAutocompleteContext) -> AutocompleteType {
    match slot.option_type {
        SlashSlotType::Channel => AutocompleteType::Channel,
        SlashSlotType::Choice | SlashSlotType::Boolean => AutocompleteType::CommandChoice,
        _ => AutocompleteType::Mention,
    }
}

fn choices<'a>(all: impl Iterator<Item = (&'a str, &'a str)>, query: &str) -> Options {
    let query = query.to_lowercase();
    let fits = |(name, value): &(&str, &str)| name.to_lowercase().contains(&query) || value.to_lowercase().contains(&query);
    let choice = |(name, value): (&str, &str)| AutocompleteOption::CommandChoice {
        name: name.to_owned().into(),
        value: value.to_owned().into(),
    };
    all.filter(fits).map(choice).collect()
}

/// The suggestions for the argument of a command that the caret is in.
pub fn slot_options(slot: &SlashSlotAutocompleteContext, channel: Option<&Channel>, members: &[Rc<GuildMember>]) -> Options {
    let query = normalize_slot_autocomplete_query(slot).text();
    let guild_id = channel.and_then(|channel| channel.guild_id);
    match (slot.option_type, channel) {
        (SlashSlotType::Choice, _) => choices(slot.choices.iter().map(|choice| (&*choice.name, &*choice.value)), &query),
        (SlashSlotType::Boolean, _) => choices([("true", "true"), ("false", "false")].into_iter(), &query),
        (SlashSlotType::User, Some(channel)) => {
            let command = slot.command_name.as_deref().unwrap_or_default();
            if matches!(command, "ban" | "kick" | "msg") {
                return build_command_arg_options(channel, command, &query, members);
            }
            let query = parse_mention_query(&query);
            match guild_id {
                None => filter_dm_users(channel, &query),
                Some(_) => filter_guild_members(members, &query, |user| can_view_channel(channel, user)),
            }
        }
        (SlashSlotType::Channel, _) => {
            guild_id.map(|guild| best_channels(&channels().get_guild_channels(guild), &query, MENTION_RESULT_LIMIT)).unwrap_or_default()
        }
        (SlashSlotType::Role, _) => guild_id
            .map(|guild| best_roles(guilds().get_guild_roles(guild, false), &query, rankings::MATCHES).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// What may be added to a command.
pub fn optional_options(asked: &SlashOptionalContext) -> Options {
    let query = asked.query.trim().text().to_lowercase();
    let fits = |text: &str| text.to_lowercase().contains(&query);
    let options = asked.options.iter().filter(|option| fits(&option.name) || fits(&option.description));
    let text = |text: &str| Str::from(text.to_owned());
    options
        .map(|option| AutocompleteOption::CommandOptionalAdd { name: text(&option.name), description: text(&option.description) })
        .collect()
}

fn user_payload(user: &User, channel: Option<&Channel>) -> ComposerInsertPayload {
    mention_frecency().record_mention(channel.and_then(|channel| channel.guild_id), user.id);
    let display = format!("@{}", format_user_tag_for_streamer_mode(user));
    mention(MentionSegmentType::User, user.id, display, format!("<@{}>", user.id))
}

fn mention(mention_type: MentionSegmentType, id: Id, display: String, wire: String) -> ComposerInsertPayload {
    ComposerInsertPayload::Mention { mention_type, id: id.to_string().into(), display: display.into(), wire: wire.into() }
}

/// `optionToPayload`: what is put in the field for it.
pub fn payload_of(option: &AutocompleteOption, channel: Option<&Channel>) -> Option<ComposerInsertPayload> {
    Some(match option {
        AutocompleteOption::Member(member) => user_payload(&member.user, channel),
        AutocompleteOption::User(user) => user_payload(user, channel),
        AutocompleteOption::Role(role) => {
            mention(MentionSegmentType::Role, role.id, format!("@{}", role.name), format!("<@&{}>", role.id))
        }
        AutocompleteOption::SpecialMention(kind) => create_special_mention_payload(*kind),
        AutocompleteOption::Channel(channel) => {
            let name = channel.name.clone().unwrap_or_default();
            mention(MentionSegmentType::Channel, channel.id, format!("#{name}"), format!("<#{}>", channel.id))
        }
        AutocompleteOption::RolesNavigation(label) => create_roles_navigation_payload((&**label).into()),
        AutocompleteOption::Emoji(emoji) => create_composer_emoji_payload(emoji),
        _ => return None,
    })
}
