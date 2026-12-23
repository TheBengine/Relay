// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelStickersArea.tsx

use base::{tr, wire, Id};
use css::ChannelStickersArea as styles;
use icons::TrashIcon;
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use state::channel_sticker;
use state::slots::{self, MenuFor};
use state::user::avatar_utils::get_sticker_url;
use ui::action_menu::MenuGroup;
use ui::commands::context_menu_commands;
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

pub fn message_sticker(sticker: &wire::Sticker) -> wire::MessageSticker {
    wire::MessageSticker {
        id: sticker.id,
        name: sticker.name.clone(),
        animated: sticker.animated,
        nsfw: sticker.nsfw.clone(),
    }
}

/// The sticker that goes along with the next message.
#[component]
pub fn ChannelStickersArea(channel_id: Id, has_attachments: bool) -> Node {
    let sticker = channel_sticker().get_pending_sticker(channel_id);
    let interacting = use_state(|| false);
    let is_animated = sticker.as_ref().is_some_and(|sticker| sticker.animated);
    let should_animate = use_should_animate(ShouldAnimateKind::Sticker, is_animated, interacting.get(), interacting.get());
    let Some(sticker) = sticker else { return Node::Empty };
    let remove = move || channel_sticker().remove_pending_sticker(channel_id);
    let about = message_sticker(&sticker);
    let open_menu = move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        let about = about.clone();
        let menu = move || {
            let about = about.clone();
            let on_close = Callback::new(|()| context_menu_commands::close());
            jsx! { <MenuGroup>{slots::STICKER_MENU_ITEMS.call(MenuFor { about, on_close })}</MenuGroup> }
        };
        context_menu_commands::open_from_event(&event, menu, Default::default());
    };
    let description = sticker.description.value().filter(|description| !description.is_empty()).cloned();
    jsx! {
        <div className={cx![styles::container, (!has_attachments).then_some(styles::standalone)]}
            data-flx="channel.channel-stickers-area.container">
            <div className={styles::content} data-flx="channel.channel-stickers-area.content">
                <div className={styles::stickerPreview} data-flx="channel.channel-stickers-area.sticker-preview">
                    <img src={get_sticker_url(sticker.id, should_animate, Some(sticker.animated), Some(320))} alt={sticker.name.clone()}
                        className={styles::stickerImage} data-flx="channel.channel-stickers-area.sticker-image.context-menu"
                        onMouseEnter={move || interacting.set(true)} onMouseLeave={move || interacting.set(false)}
                        onFocus={move || interacting.set(true)} onBlur={move || interacting.set(false)}
                        onContextMenu={open_menu} />
                </div>
                <div className={styles::stickerInfo} data-flx="channel.channel-stickers-area.sticker-info">
                    <div className={styles::stickerName} data-flx="channel.channel-stickers-area.sticker-name">
                        ":"{sticker.name.clone()}":"
                    </div>
                    {description.map(|description| jsx! {
                        <div className={styles::stickerDescription} data-flx="channel.channel-stickers-area.sticker-description">
                            {description}
                        </div>
                    })}
                </div>
                <Tooltip text={tr!("Remove sticker")}>
                    <FocusRing offset={-2}>
                        <button type="button" onClick={remove} className={styles::removeButton} aria-label={tr!("Remove sticker")}
                            data-flx="channel.channel-stickers-area.remove-button">
                            <TrashIcon weight="regular" className={styles::icon} data-flx="channel.channel-stickers-area.icon" />
                        </button>
                    </FocusRing>
                </Tooltip>
            </div>
        </div>
    }
}
