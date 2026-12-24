// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/AutocompleteOptionBuilders.ts

use crate::components::autocomplete_types::AutocompleteOption;
use base::{Id, Permissions, Str};
use editor::composer::special_mentions::SpecialMentionKind;
use std::collections::HashMap;
use state::emoji::emoji::EmojiUsageHistory;
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::expression_permission_utils::{filter_emojis_for_autocomplete, filter_stickers_for_autocomplete};
use state::member::guild_member::GuildMember;
use state::permissions::permission_utils;
use base::match_sorter::{locale_compare, match_sorter, rankings};
use state::user::nickname_utils::{get_untruncated_guild_member_nickname, get_untruncated_nickname, NameScope};
use state::{
    emoji, emoji_picker, emoji_sticker, favorite_memes, guilds, memes_picker, permission, sticker_picker, users, Channel,
    User,
};
use std::rc::Rc;
use ui_base::accessibility::accessibility;

pub const MEMBER_SEARCH_LIMIT: usize = 25;
pub const MENTION_RESULT_LIMIT: usize = 10;
pub const SPECIAL_MENTIONS: [SpecialMentionKind; 2] = [SpecialMentionKind::Everyone, SpecialMentionKind::Here];

const REACTION_AUTOCOMPLETE_LIMIT: usize = 50;
const EMOJI_ONLY_AUTOCOMPLETE_LIMIT: usize = 50;
const MIXED_AUTOCOMPLETE_LIMIT: usize = 10;
const MIN_MIXED_EMOJI_RESULTS: usize = 6;
const MIN_STICKER_RESULTS: usize = 4;
const STICKER_RESULT_BUDGET: usize = 8;
const MAX_MEME_RESULTS: usize = 4;
const FRECENT_EMOJI_RESULTS: usize = 5;
const FRECENT_STICKER_RESULTS: usize = 3;
const FRECENT_MEME_RESULTS: usize = 3;

type Options = Vec<AutocompleteOption>;

/// `name#0001` is a name and what its number begins with.
pub struct ParsedMentionQuery<'a> {
    pub username_query: &'a str,
    pub tag_query: Option<&'a str>,
}

pub fn parse_mention_query(query: &str) -> ParsedMentionQuery<'_> {
    match query.split_once('#') {
        Some((name, tag)) => ParsedMentionQuery { username_query: name, tag_query: Some(tag) },
        None => ParsedMentionQuery { username_query: query, tag_query: None },
    }
}

/// With a `#` in the query: one of the names begins so, and the number too.
fn fits_tag(query: &ParsedMentionQuery<'_>, tag: &str, names: &[&str], discriminator: &str) -> bool {
    let wanted = query.username_query.to_lowercase();
    let fits_name = wanted.is_empty() || names.iter().any(|name| name.to_lowercase().starts_with(&wanted));
    fits_name && discriminator.to_lowercase().starts_with(&tag.to_lowercase())
}

fn user_display_name(user: &User) -> Str {
    get_untruncated_nickname(user, NameScope::NoGuild, None)
}

fn member_display_name(member: &GuildMember) -> Str {
    let name = get_untruncated_guild_member_nickname(member);
    if name.is_empty() { member.user.username.clone() } else { name }
}

pub fn filter_dm_users(channel: &Channel, query: &ParsedMentionQuery<'_>) -> Options {
    let people: Vec<Rc<User>> = channel.recipient_ids.iter().filter_map(|id| users().get_user(*id)).collect();
    let wanted = query.username_query.trim();
    let mut found = match query.tag_query {
        Some(tag) => {
            let fits = |user: &Rc<User>| fits_tag(query, tag, &[&user.username, &user_display_name(user)], &user.discriminator);
            people.into_iter().filter(fits).collect()
        }
        None if wanted.is_empty() => people,
        None => match_sorter(people, wanted, rankings::MATCHES, |user| {
            vec![vec![user_display_name(user)], vec![user.username.clone()]]
        }),
    };
    found.sort_by_cached_key(|user| ByName(user_display_name(user).to_lowercase()));
    found.into_iter().take(MENTION_RESULT_LIMIT).map(AutocompleteOption::User).collect()
}

/// Sorts as `localeCompare` does.
#[derive(PartialEq, Eq)]
struct ByName(String);
impl PartialOrd for ByName {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for ByName {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        locale_compare(&self.0, &other.0)
    }
}

/// `members`: what the search answered, the best first. `may_be_named`: who is left out.
pub fn filter_guild_members(
    members: &[Rc<GuildMember>],
    query: &ParsedMentionQuery<'_>,
    may_be_named: impl Fn(Id) -> bool,
) -> Options {
    let ranks: HashMap<Id, usize> = members.iter().enumerate().rev().map(|(rank, member)| (member.user.id, rank)).collect();
    let members: Vec<Rc<GuildMember>> = members.iter().filter(|member| may_be_named(member.user.id)).cloned().collect();
    let wanted = query.username_query.trim();
    let mut found = match query.tag_query {
        Some(tag) => {
            let fits = |member: &Rc<GuildMember>| {
                let names = [&*member.user.username, &*member_display_name(member), member.nick.as_deref().unwrap_or_default()];
                fits_tag(query, tag, &names, &member.user.discriminator)
            };
            members.into_iter().filter(fits).collect()
        }
        None if wanted.is_empty() => members,
        None => match_sorter(members, wanted, rankings::MATCHES, |member| {
            vec![
                vec![member_display_name(member)],
                member.nick.iter().cloned().collect(),
                member.user.global_name.iter().cloned().collect(),
                vec![member.user.username.clone()],
            ]
        }),
    };
    found.sort_by_key(|member| ranks.get(&member.user.id).copied().unwrap_or(usize::MAX));
    found.into_iter().take(MENTION_RESULT_LIMIT).map(AutocompleteOption::Member).collect()
}

pub fn can_view_channel(channel: &Channel, user: Id) -> bool {
    channel.guild_id.is_none() || permission_utils::can(Permissions::VIEW_CHANNEL, user, channel, None, None)
}

fn can_manage_user(channel: &Channel, user: Id, wanted: Permissions) -> bool {
    let guild = channel.guild_id.and_then(|id| guilds().get_guild(id));
    users().current_user_id() != Some(user) && guild.is_some_and(|guild| permission().can_manage_user(wanted, user, &guild))
}

/// Whom `/kick`, `/ban` and `/msg` may be aimed at.
pub fn build_command_arg_options(channel: &Channel, command: &str, matched: &str, members: &[Rc<GuildMember>]) -> Options {
    let query = parse_mention_query(matched.trim());
    if channel.guild_id.is_none() {
        return if command == "msg" { filter_dm_users(channel, &query) } else { Vec::new() };
    }
    match command {
        "kick" => filter_guild_members(members, &query, |user| can_manage_user(channel, user, Permissions::KICK_MEMBERS)),
        "ban" => filter_guild_members(members, &query, |user| can_manage_user(channel, user, Permissions::BAN_MEMBERS)),
        _ => filter_guild_members(members, &query, |user| can_view_channel(channel, user)),
    }
}

pub fn build_emoji_reaction_options(channel: Option<&Channel>, matched: &str) -> Options {
    let query = matched.trim();
    let found = if query.is_empty() {
        let usable = filter_emojis_for_autocomplete(&emoji().get_all_emojis(channel), channel);
        let ranking = emoji_picker().get_reaction_ranking();
        emoji_picker().get_frecent_emojis(&usable, Some(REACTION_AUTOCOMPLETE_LIMIT), Some(&ranking))
    } else {
        emoji().search(channel, query, REACTION_AUTOCOMPLETE_LIMIT, EmojiUsageHistory::Reaction, None).to_vec()
    };
    found.into_iter().map(AutocompleteOption::Emoji).collect()
}

fn build_emoji_options(channel: Option<&Channel>, query: &str, count: usize) -> Options {
    let shows_default = accessibility().show_default_emojis_in_expression_autocomplete();
    let shows_custom = accessibility().show_custom_emojis_in_expression_autocomplete();
    if !shows_default && !shows_custom {
        return Vec::new();
    }
    let is_shown = |emoji: &FlatEmoji| if emoji.guild_id.is_some() { shows_custom } else { shows_default };
    let found = if query.is_empty() {
        let mut usable = filter_emojis_for_autocomplete(&emoji().get_all_emojis(channel), channel);
        usable.retain(|emoji| is_shown(emoji));
        emoji_picker().get_frecent_emojis(&usable, Some(count), None)
    } else {
        emoji().search(channel, query, count, EmojiUsageHistory::General, Some(&is_shown)).to_vec()
    };
    found.into_iter().map(AutocompleteOption::Emoji).collect()
}

/// `matchSorter(allMemes, query, {keys: ['name', 'altText', 'filename', 'tags'], threshold: CONTAINS})`
pub fn search_memes(query: &str) -> Vec<Rc<base::wire::FavoriteMeme>> {
    match_sorter(favorite_memes().memes().iter().cloned(), query, rankings::CONTAINS, |meme| {
        vec![vec![meme.name.clone()], meme.alt_text.cloned().into_iter().collect(), vec![meme.filename.clone()], meme.tags.clone()]
    })
}

pub fn build_emoji_autocomplete_options(channel: Option<&Channel>, matched: &str, with_media: bool) -> Options {
    let query = matched.trim();
    let has_query = !query.is_empty();
    let shows_stickers = with_media && accessibility().show_stickers_in_expression_autocomplete();
    let shows_memes = with_media && accessibility().show_memes_in_expression_autocomplete();
    let requested = if shows_stickers || shows_memes { MIXED_AUTOCOMPLETE_LIMIT } else { EMOJI_ONLY_AUTOCOMPLETE_LIMIT };
    let mut options = build_emoji_options(channel, query, if has_query { requested } else { FRECENT_EMOJI_RESULTS });
    let mut stickers = Vec::new();
    if shows_stickers {
        stickers = filter_stickers_for_autocomplete(&emoji_sticker().search_with_channel(channel, query), channel);
        if has_query {
            stickers.truncate(MIN_STICKER_RESULTS.max(STICKER_RESULT_BUDGET.saturating_sub(options.len())));
        } else {
            stickers = sticker_picker().get_frecent_stickers(&stickers, Some(FRECENT_STICKER_RESULTS));
        }
    }
    let mut memes = Vec::new();
    if shows_memes {
        if has_query {
            memes = search_memes(query);
            memes.truncate(MAX_MEME_RESULTS);
        } else {
            memes = memes_picker().get_frecent_memes(&favorite_memes().memes(), Some(FRECENT_MEME_RESULTS));
        }
    }
    if has_query {
        options.truncate(MIN_MIXED_EMOJI_RESULTS.max(requested.saturating_sub(stickers.len() + memes.len())));
    }
    options.extend(stickers.into_iter().map(AutocompleteOption::Sticker));
    options.extend(memes.into_iter().map(AutocompleteOption::Meme));
    options
}
