// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/components/stickers/StickerGridItem.tsx

use super::sticker_modals::EditGuildStickerModal;
use base::wire::Sticker;
use base::{tr, Id};
use css::StickerGridItem as styles;
use icons::{PencilIcon, Weight, XIcon};
use shared::messaging::use_near_viewport::{use_near_viewport, NearViewportOptions};
use shared::use_sticker_animation::use_sticker_animation;
use state::expressions::guild_sticker_commands;
use state::slots::{MenuFor, STICKER_MENU};
use state::user::{avatar_utils, nickname_utils};
use state::User;
use ui::commands::{context_menu_commands, modal_commands};
use ui::dialogs::ConfirmModal;
use ui::ButtonVariant;
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

pub const STICKER_SIDE: u32 = 320;

fn delete_sticker(guild_id: Id, id: Id, name: Str, on_update: Callback) {
    let run = Callback::new(move |_: bool| {
        let on_update = on_update.clone();
        ui::utils::work(async move {
            if guild_sticker_commands::remove(guild_id, id, false).await.is_ok() {
                on_update.run();
            }
        })
    });
    modal_commands::push(move || jsx! {
        <ConfirmModal title={tr!("Delete sticker")} description={tr!("Delete \"{stickerName}\"? Can't be undone.", stickerName = name.clone())}
            primaryText={tr!("Delete")} primaryVariant={ButtonVariant::Danger} onPrimary={run.clone()} />
    });
}

#[component]
pub fn StickerGridItem(guild_id: Id, sticker: Sticker, can_modify: bool, on_update: Callback) -> Node {
    let id = sticker.id;
    let name = sticker.name.clone();
    let (should_animate, interact) = use_sticker_animation(true, None, sticker.animated);
    let near = use_near_viewport(NearViewportOptions { remember_key: Some(format!("guild-sticker-tile:{id}").into()), ..Default::default() });
    let edit = with!((sticker, on_update) move || {
        let (sticker, on_update) = (sticker.clone(), on_update.clone());
        modal_commands::push(move || jsx! { <EditGuildStickerModal guildId={guild_id} sticker={sticker.clone()} onUpdate={on_update.clone()} /> });
    });
    let delete = with!((name) move || delete_sticker(guild_id, id, name.clone(), on_update.clone()));
    let open_menu = with!((sticker) move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        let sticker = sticker.clone();
        let render = move |on_close: Callback| STICKER_MENU.call(MenuFor { about: (guild_id, sticker.clone()), on_close });
        context_menu_commands::open_from_event(&event, render, Default::default());
    });
    let interacts = |is_over: bool| with!((interact) move || {
        interact.call(is_over);
    });
    let author = sticker.user.value().map(|user| jsx! {
        <div className={styles::authorInfo} data-flx="emoji.stickers.sticker-grid-item.author-info">
            {match near.is_near_viewport {
                true => jsx! {
                    <img src={avatar_utils::get_user_avatar_url(user.id, user.avatar.value().map(|avatar| &**avatar), false, None)} alt=""
                        className={styles::authorAvatar} data-flx="emoji.stickers.sticker-grid-item.author-avatar" />
                },
                false => jsx! { <div className={styles::authorAvatar} data-flx="emoji.stickers.sticker-grid-item.author-avatar-placeholder" /> },
            }}
            <span className={styles::authorName} data-flx="emoji.stickers.sticker-grid-item.author-name">
                {nickname_utils::get_display_name(&User::new(user))}
            </span>
        </div>
    });
    jsx! {
        <div ref={near.node.clone()} role="group" className={styles::container} onContextMenu={open_menu} onMouseEnter={interacts(true)}
            onMouseLeave={interacts(false)} onFocus={interacts(true)} onBlur={interacts(false)}
            data-flx="emoji.stickers.sticker-grid-item.container.context-menu">
            <div className={styles::stickerWrapper} data-flx="emoji.stickers.sticker-grid-item.sticker-wrapper">
                {near.is_near_viewport.then(|| jsx! {
                    <img src={avatar_utils::get_sticker_url(id, should_animate, Some(sticker.animated), Some(STICKER_SIDE))} alt={&name}
                        className={styles::stickerImage} data-flx="emoji.stickers.sticker-grid-item.sticker-image" />
                })}
            </div>
            <div className={styles::content} data-flx="emoji.stickers.sticker-grid-item.content">
                <div className={styles::header} data-flx="emoji.stickers.sticker-grid-item.header">
                    <span className={styles::stickerName} data-flx="emoji.stickers.sticker-grid-item.sticker-name">{&name}</span>
                </div>
                {author}
            </div>
            {can_modify.then(|| jsx! {
                <div className={styles::actions} data-flx="emoji.stickers.sticker-grid-item.actions">
                    <Tooltip text={tr!("Edit")}>
                        <FocusRing offset={-2.0} data-flx="emoji.stickers.sticker-grid-item.focus-ring">
                            <button type="button" onClick={edit} className={styles::actionButton}
                                aria-label={tr!("Edit sticker {stickerName}", stickerName = name.clone())}
                                data-flx="emoji.stickers.sticker-grid-item.action-button.edit">
                                <PencilIcon className={styles::icon} weight={Weight::Bold} data-flx="emoji.stickers.sticker-grid-item.icon" />
                            </button>
                        </FocusRing>
                    </Tooltip>
                    <Tooltip text={tr!("Delete")}>
                        <FocusRing offset={-2.0} data-flx="emoji.stickers.sticker-grid-item.focus-ring--2">
                            <button type="button" onClick={delete} className={cx![styles::actionButton, styles::deleteButton]}
                                aria-label={tr!("Delete sticker {stickerName}", stickerName = name)}
                                data-flx="emoji.stickers.sticker-grid-item.action-button.delete">
                                <XIcon className={styles::icon} weight={Weight::Bold} data-flx="emoji.stickers.sticker-grid-item.icon--2" />
                            </button>
                        </FocusRing>
                    </Tooltip>
                </div>
            })}
        </div>
    }
}
