// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/state/Emoji.ts

use crate::component_bus::EMOJI_PICKER_RERENDER;
use crate::emoji::emoji_guild_registry::{EmojiGuildRegistry, EmojiList};
use crate::emoji::emoji_picker::{
    get_custom_emoji_id_from_usage_key, get_emoji_usage_key, UNICODE_EMOJI_USAGE_KEY_PREFIX,
};
use crate::emoji::emoji_types::FlatEmoji;
use crate::expressions::expression_permission_utils::{check_emoji_availability, check_role_icon_emoji_availability};
use crate::expressions::guild_expression_tab_cache::patch_guild_emoji_cache_from_gateway;
use crate::{emoji_picker, initialization, Channel};
use base::unicode_emojis::unicode_emojis;
use base::{wire, Id, Str};
use host::synced::preferences::EmojiState;
use host::synced::{field, synced_field};
use markdown_ast::{child_nodes, flags_for, EmojiKind, MarkdownContext, Node};
use rx::Obs;
use std::collections::HashSet;
use std::rc::Rc;

const PUNCTUATION_QUERY_ALIASES: [(&str, &str); 6] = [
    ("!", "exclamation"),
    ("!!", "bangbang"),
    ("!?", "interrobang"),
    ("?", "question"),
    ("+1", "thumbsup"),
    ("-1", "thumbsdown"),
];

pub fn normalize_emoji_search_query(query: &str) -> String {
    let trimmed = markdown_ast::js::trim(query).trim_matches(':').replace(' ', "_");
    let alias = PUNCTUATION_QUERY_ALIASES.iter().find(|(punctuation, _)| *punctuation == trimmed);
    alias.map_or(trimmed, |(_, name)| name.to_string())
}

/// Whose uses put an emoji first: all of them, or only those as a reaction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EmojiUsageHistory {
    #[default]
    General,
    Reaction,
}

/// All emojis, and the color of the hands.
#[derive(Default)]
pub struct EmojiStore {
    skin_tone: Obs<Str>,
    registry: EmojiGuildRegistry,
}

rx::store!(pub fn emoji() -> EmojiStore = EmojiStore::default(););

fn collect_emojis(nodes: &[&Node], into: &mut Vec<EmojiKind>) {
    for node in nodes {
        if let Node::Emoji { kind, .. } = node {
            into.push(kind.clone());
        }
        collect_emojis(&child_nodes(node), into);
    }
}

fn guild_of(channel: Option<&Channel>) -> Option<Id> {
    channel.and_then(|channel| channel.guild_id)
}

impl EmojiStore {
    /// Empty: none was chosen.
    pub fn skin_tone(&self) -> Str {
        self.skin_tone.get()
    }

    pub fn set_skin_tone(&self, skin_tone: &str) {
        self.skin_tone.set(skin_tone.to_string().into());
        unicode_emojis().set_default_skin_tone(skin_tone);
    }

    pub fn get_guild_emoji(&self, guild_id: Id) -> EmojiList {
        self.registry.get_guild_emojis(guild_id)
    }

    pub fn get_emoji_by_id(&self, emoji_id: Id) -> Option<Rc<FlatEmoji>> {
        self.registry.get_custom_emoji_by_id(emoji_id)
    }

    fn find_by_surrogate(&self, surrogate: &str, otherwise: &str) -> Option<Rc<FlatEmoji>> {
        self.registry.find_base_unicode_emoji(unicode_emojis().surrogate_name(surrogate).unwrap_or(otherwise))
    }

    fn find_message_emojis(&self, content: &str) -> Vec<Rc<FlatEmoji>> {
        let nodes = markdown_ast::parse(content, flags_for(MarkdownContext::StandardWithJumbo));
        let mut found = Vec::new();
        collect_emojis(&nodes.iter().collect::<Vec<_>>(), &mut found);
        let emoji = |kind: &EmojiKind| match kind {
            EmojiKind::Custom { id, .. } => self.get_emoji_by_id(Id::parse(id)?),
            EmojiKind::Standard { raw, name, .. } => self.find_by_surrogate(raw, name),
        };
        found.iter().filter_map(emoji).collect()
    }

    pub fn record_message_emoji_uses(&self, channel: Option<&Channel>, content: &str) {
        let emojis = self.find_message_emojis(content);
        let usable = emojis.iter().filter(|emoji| check_emoji_availability(emoji, channel).can_use);
        let usage_keys: Vec<Str> = usable.map(|emoji| get_emoji_usage_key(emoji)).collect();
        emoji_picker().record_message_emoji_uses(&usage_keys);
    }

    /// `name`: the emoji itself, if it has no id.
    pub fn record_reaction_emoji_use(&self, id: Option<Id>, name: &str) {
        let resolved = match id {
            Some(id) => self.get_emoji_by_id(id),
            None => self.find_by_surrogate(name, ""),
        };
        if let Some(resolved) = resolved {
            emoji_picker().record_reaction_emoji_use(get_emoji_usage_key(&resolved));
        }
    }

    pub fn get_emoji_by_usage_key(&self, emoji_key: &str) -> Option<Rc<FlatEmoji>> {
        match emoji_key.strip_prefix(UNICODE_EMOJI_USAGE_KEY_PREFIX) {
            Some(name) => self.registry.find_base_unicode_emoji(name),
            None => self.get_emoji_by_id(get_custom_emoji_id_from_usage_key(emoji_key)?),
        }
    }

    pub fn find_custom_emoji_for_shortcode(
        &self,
        channel: Option<&Channel>,
        emoji_name: &str,
        guild_id_fallback: Option<Id>,
    ) -> Option<Rc<FlatEmoji>> {
        self.registry.get_custom_emoji_by_display_name(guild_of(channel).or(guild_id_fallback), emoji_name)
    }

    /// What stands in the message: `<a:name:id>`, or `:name::skin-tone-1:`.
    pub fn get_emoji_markdown(&self, emoji: &FlatEmoji) -> String {
        let name = &emoji.unique_name;
        if let Some(id) = emoji.id {
            return format!("<{}:{name}:{id}>", if emoji.animated { "a" } else { "" });
        }
        if emoji.has_skin_tones() {
            let skin_tone = self.skin_tone();
            if let Some(tone) = unicode_emojis().surrogate_name(&skin_tone).filter(|_| !skin_tone.is_empty()) {
                return format!(":{name}::{tone}:");
            }
        }
        format!(":{name}:")
    }

    pub fn get_all_emojis(&self, channel: Option<&Channel>) -> EmojiList {
        self.registry.get_all_emojis(guild_of(channel))
    }

    /// Favorites, then those that were used often, then the four that everybody begins with.
    pub fn get_quick_reaction_emojis(&self, channel: Option<&Channel>, count: usize) -> Vec<Rc<FlatEmoji>> {
        let picker = emoji_picker();
        let ranking = picker.get_reaction_ranking();
        let favorites = picker.favorite_emojis();
        let keys =
            favorites.iter().chain(picker.get_frecent_emoji_keys(&ranking)).chain(picker.get_default_emoji_keys());
        let mut seen = HashSet::new();
        let found = keys.filter_map(|key| {
            let emoji = self.get_emoji_by_usage_key(key)?;
            let identity = emoji.id.map_or_else(|| emoji.unique_name.clone(), |id| id.to_string().into());
            let new = !seen.contains(&identity) && check_emoji_availability(&emoji, channel).can_use;
            new.then(|| {
                seen.insert(identity);
                emoji
            })
        });
        found.take(count).collect()
    }

    /// `count` 0 is all. Only what may be used in the channel and `filter` lets through.
    pub fn search(
        &self,
        channel: Option<&Channel>,
        query: &str,
        count: usize,
        history: EmojiUsageHistory,
        filter: Option<&dyn Fn(&FlatEmoji) -> bool>,
    ) -> EmojiList {
        let can_use = |emoji: &FlatEmoji| {
            filter.is_none_or(|filter| filter(emoji)) && check_emoji_availability(emoji, channel).can_use
        };
        self.registry.search(guild_of(channel), &normalize_emoji_search_query(query), count, can_use, history)
    }

    pub fn get_all_emojis_for_role_icon(&self, guild_id: Id) -> EmojiList {
        self.registry.get_all_emojis(Some(guild_id))
    }

    pub fn search_for_role_icon(&self, guild_id: Id, query: &str) -> EmojiList {
        let can_use = |emoji: &FlatEmoji| check_role_icon_emoji_availability(emoji, guild_id).can_use;
        let query = normalize_emoji_search_query(query);
        self.registry.search(Some(guild_id), &query, 0, can_use, EmojiUsageHistory::General)
    }

    pub fn handle_gateway_ready(&self, guilds: &[wire::GuildReady]) {
        let is_stale = rx::untracked(|| initialization().is_stale());
        if is_stale {
            let present: HashSet<Id> = guilds.iter().map(|guild| guild.id).collect();
            let gone = self.registry.guild_ids().into_iter().filter(|id| !present.contains(id));
            gone.for_each(|guild_id| self.handle_guild_delete(guild_id));
        } else {
            self.registry.reset();
        }
        let mut changed = !is_stale;
        for guild in guilds {
            changed |= self.registry.update_guild(guild.id, guild.emojis.value().map(|emojis| &emojis[..]));
        }
        if changed {
            EMOJI_PICKER_RERENDER.dispatch(());
        }
    }

    pub fn handle_guild_update(&self, guild_id: Id, emojis: Option<&[wire::Emoji]>) {
        if emojis.is_some() {
            self.registry.update_guild(guild_id, emojis);
        }
        EMOJI_PICKER_RERENDER.dispatch(());
    }

    pub fn handle_guild_emoji_updated(&self, guild_id: Id, emojis: &[wire::Emoji]) {
        self.registry.update_guild(guild_id, Some(emojis));
        patch_guild_emoji_cache_from_gateway(guild_id, emojis);
        EMOJI_PICKER_RERENDER.dispatch(());
    }

    pub fn handle_guild_delete(&self, guild_id: Id) {
        self.registry.delete_guild(guild_id);
        EMOJI_PICKER_RERENDER.dispatch(());
    }
}

pub fn start() {
    let to_message = |store: &EmojiStore| EmojiState { skin_tone: store.skin_tone(), ..Default::default() };
    // The source tells `UnicodeEmojis` only at the start; a color chosen on another computer came there with the next.
    let apply_message = |store: &EmojiStore, message: &EmojiState| store.set_skin_tone(&message.skin_tone);
    synced_field(field::EMOJI, emoji(), to_message, apply_message).start();
}
