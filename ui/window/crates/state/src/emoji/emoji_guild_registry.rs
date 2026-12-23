// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/state/Emoji.ts

//! Every emoji there is: those that everybody has, then those of the communities. Nothing here is observed; whoever
//! shows a list hears of changes by `component_bus::EMOJI_PICKER_RERENDER`.

use crate::emoji::emoji::EmojiUsageHistory;
use crate::emoji::emoji_search_index::EmojiSearchIndex;
use crate::emoji::emoji_types::FlatEmoji;
use crate::{emoji_picker, guild_list, Guild};
use base::unicode_emojis::unicode_emojis;
use base::{wire, Id, Str};
use std::cell::{OnceCell, RefCell};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use ui::utils::compare_strings::compare_strings;

const MAX_ALL_EMOJI_CONTEXT_CACHE_SIZE: usize = 4;

pub type EmojiList = Rc<[Rc<FlatEmoji>]>;

#[derive(Default)]
struct BaseUnicodeEmojiIndex {
    emojis: EmojiList,
    by_usage_name: HashMap<&'static str, Rc<FlatEmoji>>,
    reserved_names: HashSet<String>,
}
impl BaseUnicodeEmojiIndex {
    fn new() -> Self {
        let mut this = Self::default();
        let flat = |emoji: &Rc<_>| Rc::new(FlatEmoji::from_unicode(Rc::clone(emoji)));
        this.emojis = unicode_emojis().all().iter().map(flat).collect();
        for emoji in this.emojis.iter() {
            let Some(unicode) = &emoji.unicode else { continue };
            this.by_usage_name.insert(unicode.unique_name, emoji.clone());
            this.reserved_names.extend(unicode.names.iter().map(|name| name.to_lowercase()));
        }
        this
    }
}

/// What can be typed in one community: its own emojis come first and keep their names.
struct EmojiContext {
    guild_id: Option<Id>,
    guilds: Rc<[Rc<Guild>]>,
    emojis: EmojiList,
    custom_emojis_by_lower_name: HashMap<String, Rc<FlatEmoji>>,
    search_index: OnceCell<EmojiSearchIndex>,
}

fn compare_guild_emoji_names(a: &Rc<FlatEmoji>, b: &Rc<FlatEmoji>) -> Ordering {
    compare_strings(&a.name.to_lowercase(), &b.name.to_lowercase())
        .then_with(|| compare_strings(&a.name, &b.name))
        .then(a.id.cmp(&b.id))
}

/// Gives the second emoji of a name another: `blob~1`.
struct DisplayNames<'a> {
    reserved: &'a HashSet<String>,
    taken: HashSet<String>,
    next_suffix: HashMap<String, u32>,
}
impl DisplayNames<'_> {
    fn is_taken(&self, name: &str) -> bool {
        self.taken.contains(name) || self.reserved.contains(name)
    }
    fn take(&mut self, emoji: &FlatEmoji) -> Str {
        let lower_name = emoji.name.to_lowercase();
        if !self.is_taken(&lower_name) {
            self.taken.insert(lower_name);
            return emoji.name.clone();
        }
        let mut suffix = self.next_suffix.get(&lower_name).copied().unwrap_or(1);
        while self.is_taken(&format!("{lower_name}~{suffix}")) {
            suffix += 1;
        }
        self.taken.insert(format!("{lower_name}~{suffix}"));
        self.next_suffix.insert(lower_name, suffix + 1);
        format!("{}~{suffix}", emoji.name).into()
    }
}

#[derive(Default)]
pub(super) struct EmojiGuildRegistry {
    base: OnceCell<BaseUnicodeEmojiIndex>,
    guilds: RefCell<HashMap<Id, EmojiList>>,
    custom_emojis_by_id: RefCell<HashMap<Id, Rc<FlatEmoji>>>,
    /// The oldest first.
    contexts: RefCell<Vec<Rc<EmojiContext>>>,
}

impl EmojiGuildRegistry {
    fn base(&self) -> &BaseUnicodeEmojiIndex {
        self.base.get_or_init(BaseUnicodeEmojiIndex::new)
    }
    pub fn find_base_unicode_emoji(&self, name: &str) -> Option<Rc<FlatEmoji>> {
        let unicode_emoji = unicode_emojis().find_by_shortcode_name(name)?;
        self.base().by_usage_name.get(unicode_emoji.unique_name).cloned()
    }

    pub fn guild_ids(&self) -> Vec<Id> {
        self.guilds.borrow().keys().copied().collect()
    }

    pub fn reset(&self) {
        self.guilds.borrow_mut().clear();
        self.custom_emojis_by_id.borrow_mut().clear();
        self.contexts.borrow_mut().clear();
    }

    /// Whether there was something.
    pub fn delete_guild(&self, guild_id: Id) -> bool {
        let Some(gone) = self.guilds.borrow_mut().remove(&guild_id) else { return false };
        let mut by_id = self.custom_emojis_by_id.borrow_mut();
        gone.iter().filter_map(|emoji| emoji.id).for_each(|id| {
            by_id.remove(&id);
        });
        self.contexts.borrow_mut().clear();
        true
    }

    /// Whether something is new.
    pub fn update_guild(&self, guild_id: Id, guild_emojis: Option<&[wire::Emoji]>) -> bool {
        let Some(guild_emojis) = guild_emojis else { return self.delete_guild(guild_id) };
        let mut records: Vec<_> =
            guild_emojis.iter().map(|emoji| Rc::new(FlatEmoji::from_guild(guild_id, emoji))).collect();
        records.sort_by_key(|emoji| std::cmp::Reverse(emoji.id));
        let known = self.guilds.borrow().get(&guild_id).cloned();
        if known.is_some_and(|known| *known == *records) {
            return false;
        }
        self.delete_guild(guild_id);
        let by_id = records.iter().filter_map(|emoji| Some((emoji.id?, emoji.clone())));
        self.custom_emojis_by_id.borrow_mut().extend(by_id);
        self.guilds.borrow_mut().insert(guild_id, records.into());
        self.contexts.borrow_mut().clear();
        true
    }

    pub fn get_guild_emojis(&self, guild_id: Id) -> EmojiList {
        self.guilds.borrow().get(&guild_id).cloned().unwrap_or_default()
    }

    pub fn get_custom_emoji_by_id(&self, emoji_id: Id) -> Option<Rc<FlatEmoji>> {
        self.custom_emojis_by_id.borrow().get(&emoji_id).cloned()
    }

    pub fn get_custom_emoji_by_display_name(&self, guild_id: Option<Id>, name: &str) -> Option<Rc<FlatEmoji>> {
        self.get_emoji_context(guild_id).custom_emojis_by_lower_name.get(&name.to_lowercase()).cloned()
    }

    pub fn get_all_emojis(&self, guild_id: Option<Id>) -> EmojiList {
        self.get_emoji_context(guild_id).emojis.clone()
    }

    /// `count` 0 is all of them.
    pub fn search(
        &self,
        guild_id: Option<Id>,
        query: &str,
        count: usize,
        can_use: impl Fn(&FlatEmoji) -> bool,
        history: EmojiUsageHistory,
    ) -> EmojiList {
        let context = self.get_emoji_context(guild_id);
        if query.is_empty() {
            if count == 0 {
                return context.emojis.clone();
            }
            return context.emojis.iter().take(count).cloned().collect();
        }
        let index = context.search_index.get_or_init(|| EmojiSearchIndex::new(&context.emojis));
        let ranking = match history {
            EmojiUsageHistory::Reaction => emoji_picker().get_reaction_ranking(),
            EmojiUsageHistory::General => emoji_picker().get_ranking(),
        };
        index.search(query, count, can_use, |emoji| emoji_picker().get_usage_score(emoji, &ranking)).into()
    }

    fn get_emoji_context(&self, guild_id: Option<Id>) -> Rc<EmojiContext> {
        let guilds = guild_list().guilds();
        let mut contexts = self.contexts.borrow_mut();
        if let Some(index) = contexts.iter().position(|context| context.guild_id == guild_id) {
            if Rc::ptr_eq(&contexts[index].guilds, &guilds) {
                return contexts[index].clone();
            }
            contexts[index] = Rc::new(self.build_emoji_context(guild_id, guilds));
            return contexts[index].clone();
        }
        let context = Rc::new(self.build_emoji_context(guild_id, guilds));
        contexts.push(context.clone());
        if contexts.len() > MAX_ALL_EMOJI_CONTEXT_CACHE_SIZE {
            contexts.remove(0);
        }
        context
    }

    fn build_emoji_context(&self, guild_id: Option<Id>, guilds: Rc<[Rc<Guild>]>) -> EmojiContext {
        let base = self.base();
        let known = self.guilds.borrow();
        let mut custom_emojis_by_lower_name = HashMap::new();
        let mut result = base.emojis.to_vec();
        let mut names =
            DisplayNames { reserved: &base.reserved_names, taken: HashSet::new(), next_suffix: HashMap::new() };
        let others = guilds.iter().map(|guild| guild.id).filter(|id| Some(*id) != guild_id);
        for emojis in guild_id.into_iter().chain(others).filter_map(|id| known.get(&id)) {
            let mut by_name = emojis.to_vec();
            by_name.sort_by(compare_guild_emoji_names);
            let mut display_names: HashMap<Option<Id>, Str> =
                by_name.iter().map(|emoji| (emoji.id, names.take(emoji))).collect();
            for emoji in emojis.iter() {
                let name = display_names.remove(&emoji.id).unwrap_or_else(|| emoji.name.clone());
                let lower_name = name.to_lowercase();
                let flat =
                    if name == emoji.name { emoji.clone() } else { Rc::new(FlatEmoji { name, ..(**emoji).clone() }) };
                result.push(flat.clone());
                custom_emojis_by_lower_name.insert(lower_name, flat);
            }
        }
        let emojis = if custom_emojis_by_lower_name.is_empty() { base.emojis.clone() } else { result.into() };
        EmojiContext { guild_id, guilds, emojis, custom_emojis_by_lower_name, search_index: OnceCell::new() }
    }
}
