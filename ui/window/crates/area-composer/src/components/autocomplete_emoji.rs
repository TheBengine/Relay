// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/AutocompleteEmoji.tsx

use super::autocomplete_expression_icons::{AutocompleteEmojiIcon, AutocompleteMemePreview, AutocompleteStickerIcon};
use super::autocomplete_item::AutocompleteItem;
use super::autocomplete_lists::{joined_tags, rows, sticker_description};
use super::autocomplete_types::{AutocompleteList, AutocompleteOption};
use base::{texts, tr};
use css::AutocompleteEmoji as styles;
use state::guilds;
use view::prelude::*;

fn section_heading(text: Str) -> Node {
    jsx! {
        <div className={styles::sectionHeading} data-flx="channel.autocomplete-emoji.section-heading.section-heading">{text}</div>
    }
}

fn divider(shown: bool, flx: &'static str) -> Option<Node> {
    shown.then(|| jsx! { <div className={styles::divider} aria-hidden="true" data-flx={flx} /> })
}

/// Emojis, then stickers, then saved media.
pub fn autocomplete_emoji(list: &AutocompleteList) -> Node {
    let has = |wanted: fn(&AutocompleteOption) -> bool| list.options.iter().any(wanted);
    let has_emojis = has(|option| matches!(option, AutocompleteOption::Emoji(_)));
    let has_stickers = has(|option| matches!(option, AutocompleteOption::Sticker(_)));
    let has_memes = has(|option| matches!(option, AutocompleteOption::Meme(_)));
    let emojis = has_emojis.then(|| {
        let emojis = rows(list, |index, option| {
            let AutocompleteOption::Emoji(emoji) = option else { return None };
            let from = match emoji.guild_id {
                Some(id) => guilds().get_guild(id).map(|guild| guild.name.clone()),
                None => Some(tr!("Default emoji")),
            };
            Some(jsx! {
                <AutocompleteItem key={emoji.name.clone()} list={list.clone()} index={index}
                    name={format!(":{}:", emoji.name).into_node()} description={from}
                    icon={jsx! { <AutocompleteEmojiIcon emoji={emoji.clone()} /> }}
                    data-flx="channel.autocomplete-emoji.autocomplete-item.emoji-select" />
            })
        });
        let divider = divider(has_stickers || has_memes, "channel.autocomplete-emoji.divider");
        jsx! { <>{section_heading(tr!(texts::EMOJIS))}{emojis}{divider}</> }
    });
    let stickers = has_stickers.then(|| {
        let stickers = rows(list, |index, option| {
            let AutocompleteOption::Sticker(sticker) = option else { return None };
            let icon = jsx! {
                <AutocompleteStickerIcon sticker={sticker.clone()} is_interacting={list.is_active(index)} area="emoji" />
            };
            Some(jsx! {
                <AutocompleteItem key={sticker.id} list={list.clone()} index={index} name={sticker.name.clone().into_node()}
                    description={sticker_description(sticker)} icon={icon}
                    data-flx="channel.autocomplete-emoji.autocomplete-item.select" />
            })
        });
        let divider = divider(has_memes, "channel.autocomplete-emoji.divider--2");
        jsx! { <>{section_heading(tr!(texts::STICKERS))}{stickers}{divider}</> }
    });
    let memes = has_memes.then(|| {
        let memes = rows(list, |index, option| {
            let AutocompleteOption::Meme(meme) = option else { return None };
            let icon = jsx! {
                <div className={styles::memeIconWrapper} data-flx="channel.autocomplete-emoji.meme-icon-wrapper">
                    <AutocompleteMemePreview meme={meme.clone()} />
                </div>
            };
            Some(jsx! {
                <AutocompleteItem key={meme.id} list={list.clone()} index={index} name={meme.name.clone().into_node()}
                    description={joined_tags(&meme.tags)} icon={icon}
                    data-flx="channel.autocomplete-emoji.autocomplete-item.select--2" />
            })
        });
        jsx! { <>{section_heading(tr!(texts::MEDIA))}{memes}</> }
    });
    jsx! { <>{emojis}{stickers}{memes}</> }
}
