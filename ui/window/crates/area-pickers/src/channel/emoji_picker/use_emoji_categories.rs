// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/emoji_picker/hooks/useEmojiCategories.ts and useVirtualRows.ts

use crate::channel::pickers::shared::picker_rows::{
    build_picker_rows, group_by_guild_in_guild_list_order, PickerRow, PickerRowsOptions, PickerSection, Same,
};
use base::unicode_emojis::{unicode_emojis, UnicodeEmojis};
use base::Id;
use state::emoji::emoji::EmojiUsageHistory;
use state::emoji::emoji_types::FlatEmoji;
use state::emoji_picker;
use std::rc::Rc;
use view::prelude::*;

pub type Emojis = Same<[Rc<FlatEmoji>]>;

#[derive(Clone, PartialEq)]
pub struct EmojiRows {
    pub rows: Same<[PickerRow<FlatEmoji>]>,
    pub guild_ids: Vec<Id>,
    pub unicode_categories: Vec<&'static str>,
    pub has_frequently_used: bool,
}

fn unicode_sections(all_emojis: &[Rc<FlatEmoji>]) -> Vec<(&'static str, Vec<Rc<FlatEmoji>>)> {
    let known = unicode_emojis();
    let mut sections: Vec<_> = known.categories().map(|category| (category, Vec::new())).collect();
    for emoji in all_emojis {
        let category = emoji.unicode.as_ref().and_then(|unicode| known.category_of(unicode));
        if let Some((_, emojis)) = sections.iter_mut().find(|(of, _)| Some(*of) == category) {
            emojis.push(emoji.clone());
        }
    }
    sections.retain(|(_, emojis)| !emojis.is_empty());
    for (_, emojis) in &mut sections {
        emojis.sort_by_key(|emoji| emoji.unicode.as_ref().map(|unicode| unicode.index));
    }
    sections
}

/// All rows of the picker. What was used often stays as it was when the picker opened.
pub fn use_emoji_rows(
    is_searching: bool,
    rendered: Emojis,
    all_emojis: Emojis,
    per_row: usize,
    history: EmojiUsageHistory,
) -> EmojiRows {
    let ranking = use_memo((), || {
        rx::untracked(|| match history {
            EmojiUsageHistory::Reaction => emoji_picker().get_reaction_ranking(),
            EmojiUsageHistory::General => emoji_picker().get_ranking(),
        })
    });
    let frequent = use_memo(all_emojis.clone(), || {
        Same::from(emoji_picker().get_frecent_emojis(&all_emojis, Some(42), Some(&ranking)))
    });
    let deps = (is_searching, rendered.clone(), all_emojis.clone(), frequent.clone(), per_row);
    use_computed(
        deps,
        with!((rendered, all_emojis) move || {
            let favorites = emoji_picker().get_favorite_emojis(&all_emojis);
            let by_guild = group_by_guild_in_guild_list_order(&all_emojis);
            let unicode = unicode_sections(&all_emojis);
            let unicode_categories = unicode.iter().map(|(category, _)| *category).collect();
            let extra_sections = unicode.into_iter().map(|(category, items)| PickerSection {
                category: category.into(),
                name: UnicodeEmojis::category_label(category).to_owned().into(),
                items,
                guild_id: None,
            });
            let rows = build_picker_rows(PickerRowsOptions {
                is_searching,
                rendered: &rendered,
                favorites: &favorites,
                frequent: &frequent,
                by_guild: &by_guild,
                extra_sections: extra_sections.collect(),
                per_row,
                is_collapsed: &|category| emoji_picker().is_category_collapsed(category),
                favorites_label: "Favorited",
                frequent_label: "Frequently used",
            });
            EmojiRows {
                rows: rows.into(),
                guild_ids: by_guild.keys().copied().collect(),
                unicode_categories,
                has_frequently_used: !frequent.is_empty(),
            }
        }),
    )
}
