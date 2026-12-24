// SPDX-License-Identifier: AGPL-3.0-or-later
// From StickerItem in fluxer_app/src/features/channel/components/MessageAttachments.tsx and
// emoji/hooks/useStickerAnimation.ts

use base::wire::MessageSticker;
use css::MessageAttachments as styles;
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use state::slots::{MenuFor, MessageMenu, StickerPopout, MESSAGE_MENU, STICKER_MENU_ITEMS, STICKER_POPOUT};
use state::user::avatar_utils::get_sticker_url;
use state::{Channel, Message};
use std::rc::Rc;
use ui::commands::context_menu_commands::open_from_event;
use view::prelude::*;

const STICKER_SIZE: u32 = 320;
const STICKER_PREVIEW_SIZE: u32 = 160;

#[component]
pub fn StickerItem(
    sticker: MessageSticker,
    message: Rc<Message>,
    source_channel: Option<Rc<Channel>>,
    handle_delete: Option<Callback<bool>>,
) -> Node {
    let is_interacting = use_state(|| false);
    let moving = sticker.animated;
    let now = is_interacting.get();
    let should_animate = use_should_animate(ShouldAnimateKind::Sticker, moving, now, now);
    let preview_animates = use_should_animate(ShouldAnimateKind::Sticker, moving, true, true);
    let url = |animated: bool, size: u32| get_sticker_url(sticker.id, animated, Some(moving), Some(size));
    let preview_url = url(preview_animates, STICKER_PREVIEW_SIZE);
    let menu = with!((sticker) move |e: MouseEvent| {
        e.prevent_default();
        e.stop_propagation();
        let (sticker, message) = (sticker.clone(), message.clone());
        let (source_channel, on_delete) = (source_channel.clone(), handle_delete.clone());
        open_from_event(&e, move |on_close: Callback| {
            let items = STICKER_MENU_ITEMS.call(MenuFor { about: sticker.clone(), on_close: on_close.clone() });
            MESSAGE_MENU.call(MessageMenu {
                message: message.clone(),
                source_channel: source_channel.clone(),
                on_delete: on_delete.clone(),
                on_close,
                link_url: None,
                inline_media_items: None,
                media_links: None,
                inline_sticker_items: Some(items),
                media_submenu: None,
                hide_reply: false,
            })
        }, Default::default());
    });
    let child = jsx! {
        <button
            type="button"
            aria-label={sticker.name.clone()}
            className={cx![styles::stickerWrapper, styles::stickerWrapperInteractive]}
            data-message-sticker="true"
            onContextMenu={menu}
            data-flx="channel.message-attachments.sticker-item.sticker-wrapper.reveal-click"
            onMouseEnter={move || is_interacting.set(true)}
            onMouseLeave={move || is_interacting.set(false)}
            onFocus={move || is_interacting.set(true)}
            onBlur={move || is_interacting.set(false)}
        >
            <img
                src={url(should_animate, STICKER_SIZE)}
                alt={sticker.name.clone()}
                className={styles::stickerImage}
                width="160"
                height="160"
                data-flx="channel.message-attachments.sticker-item.sticker-image"
            />
        </button>
    };
    if STICKER_POPOUT.is_filled() {
        STICKER_POPOUT.call(StickerPopout { sticker, preview_url, child })
    } else {
        child
    }
}

pub fn stickers(
    list: &[MessageSticker],
    message: &Rc<Message>,
    source_channel: Option<&Rc<Channel>>,
    handle_delete: Option<&Callback<bool>>,
    flx: &'static str,
) -> Option<Node> {
    if list.is_empty() {
        return None;
    }
    let item = |sticker: &MessageSticker| jsx! {
        <StickerItem
            key={sticker.id.to_string()}
            sticker={sticker.clone()}
            message={message.clone()}
            sourceChannel={source_channel.cloned()}
            handleDelete={handle_delete.cloned()}
        />
    };
    Some(jsx! { <div className={styles::stickersContainer} data-flx={flx}>{list.iter().map(item).collect::<Vec<Node>>()}</div> })
}
