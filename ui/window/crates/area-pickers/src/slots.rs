// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::channel::pickers::gif::gif_picker::open_gif_picker_select_modal;
use crate::expressions::emoji_picker_popout::EmojiPickerPopout;
use crate::expressions::expression_info_card::About;
use crate::expressions::expression_info_popout::ExpressionInfoPopout;
use crate::expressions::expression_picker_popout::{ExpressionPickerPopout, ALL_TABS};
use state::component_bus::ExpressionTab;
use crate::expressions::use_media_favorite::{is_favorite, toggle_favorite};
use crate::menus::emoji_context_menu_items::{EmojiContextMenuItems, EmojiInlineMenuItems};
use crate::menus::sticker_context_menu_items::{StickerContextMenuItems, StickerInlineMenuItems};
use base::{Id, Str};
use state::emoji::emoji::EmojiUsageHistory;
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::expression_metadata_commands::ExpressionKind;
use state::expressions::expression_permission_utils::check_emoji_availability;
use state::expressions::guild_sticker::GuildSticker;
use state::slots::{self, EmojiMenu, EmojiPick, EmojiPopout, ExpressionPicker, MenuFor, MessageMenu, StickerMenu, StickerPopout};
use state::{emoji, emoji_sticker, messaging_messages, Channel};
use std::rc::Rc;
use ui::commands::context_menu_commands::open_from_event;
use view::prelude::*;

type Picked = (Rc<FlatEmoji>, bool);

fn expression_picker(ExpressionPicker { channel, only_emojis, on_emoji_select, on_close }: ExpressionPicker) -> Node {
    let select = move |picked: Picked| {
        on_emoji_select.call(picked);
    };
    let tabs: &'static [ExpressionTab] = if only_emojis { &[ExpressionTab::Emojis] } else { ALL_TABS };
    jsx! { <ExpressionPickerPopout channelId={channel} visibleTabs={tabs} onEmojiSelect={select} onClose={on_close} /> }
}

fn emoji_picker(EmojiPick { on_select, on_close, channel, as_reaction }: EmojiPick) -> Node {
    let select = move |picked: Picked| {
        on_select.call(picked);
    };
    let history = if as_reaction { EmojiUsageHistory::Reaction } else { EmojiUsageHistory::General };
    jsx! { <EmojiPickerPopout channelId={channel} usageHistory={history} handleSelect={select} onClose={on_close} /> }
}

/// Given when the emoji may not be used in the channel, with why.
fn emoji_lock((id, channel): (Id, Rc<Channel>)) -> Option<Option<Str>> {
    untracked(|| {
        let check = check_emoji_availability(&*emoji().get_emoji_by_id(id)?, Some(&channel));
        (!check.can_use).then_some(check.lock_reason)
    })
}

fn emoji_popout(EmojiPopout { emoji, guild, name, label, preview_url, child }: EmojiPopout) -> Node {
    let id = emoji.and_then(|id| Id::parse(&id));
    let about = id.map_or(About::DefaultEmoji, |id| About::Custom(ExpressionKind::Emoji, id, guild));
    jsx! {
        <ExpressionInfoPopout about={about} label={label} displayName={name} previewUrl={preview_url}>{child}</ExpressionInfoPopout>
    }
}

fn sticker_popout(StickerPopout { sticker, preview_url, child }: StickerPopout) -> Node {
    let guild = emoji_sticker().get_sticker_by_id(sticker.id).map(|known| known.guild_id);
    jsx! {
        <ExpressionInfoPopout about={About::Custom(ExpressionKind::Sticker, sticker.id, guild)} label={sticker.name.clone()}
            displayName={sticker.name} previewUrl={preview_url}>{child}</ExpressionInfoPopout>
    }
}

fn sticker_menu_items(MenuFor { about, on_close }: MenuFor<base::wire::MessageSticker>) -> Node {
    let sticker = emoji_sticker().get_sticker_by_id(about.id).unwrap_or_else(|| {
        Rc::new(GuildSticker::new(
            Id::default(),
            &base::wire::Sticker { id: about.id, name: about.name, animated: about.animated, ..Default::default() },
        ))
    });
    jsx! { <StickerInlineMenuItems sticker={sticker} onClose={on_close} /> }
}

fn open_sticker_menu(StickerMenu { sticker, event }: StickerMenu) {
    let menu = move |on_close: Callback| jsx! { <StickerContextMenuItems sticker={sticker.clone()} onClose={on_close} /> };
    open_from_event(&event, menu, Default::default());
}

/// With the menu of its message around it, where there is one.
fn open_emoji_menu(asked: EmojiMenu) {
    let id = Id::parse(&asked.emoji);
    let known = id.and_then(|id| untracked(|| emoji().get_emoji_by_id(id)));
    let of_menu = known.unwrap_or_else(|| {
        Rc::new(FlatEmoji {
            id,
            guild_id: asked.guild,
            unique_name: asked.name.clone(),
            name: asked.name,
            animated: asked.animated,
            ..FlatEmoji::default()
        })
    });
    let message = asked.channel.zip(asked.message);
    let message =
        message.and_then(|(channel, message)| untracked(|| messaging_messages().get_message(channel, message)));
    let extra = asked.extra;
    let menu = move |on_close: Callback| {
        let Some(message) = &message else {
            let below = extra.as_ref().map(|extra| extra.call(on_close.clone()));
            return jsx! { <><EmojiContextMenuItems emoji={of_menu.clone()} onClose={on_close} />{below}</> };
        };
        let items = jsx! { <EmojiInlineMenuItems emoji={of_menu.clone()} onClose={on_close.clone()} /> };
        slots::MESSAGE_MENU.call(MessageMenu {
            message: message.clone(),
            source_channel: None,
            on_delete: None,
            on_close,
            link_url: None,
            inline_media_items: None,
            inline_sticker_items: Some(items),
            media_links: None,
            media_submenu: None,
            hide_reply: false,
        })
    };
    open_from_event(&asked.event, menu, Default::default());
}

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    slots::EXPRESSION_PICKER.fill(expression_picker);
    slots::EMOJI_PICKER.fill(emoji_picker);
    slots::GIF_PICKER.fill(open_gif_picker_select_modal);
    slots::EMOJI_LOCK.fill(emoji_lock);
    slots::EMOJI_POPOUT.fill(emoji_popout);
    slots::EMOJI_MENU.fill(open_emoji_menu);
    slots::STICKER_POPOUT.fill(sticker_popout);
    slots::STICKER_MENU_ITEMS.fill(sticker_menu_items);
    slots::OPEN_STICKER_MENU.fill(open_sticker_menu);
    slots::MEDIA_IS_FAVORITE.fill(is_favorite);
    slots::TOGGLE_MEDIA_FAVORITE.fill(toggle_favorite);
}
