// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/components/stickers/StickerGridItem.tsx

use super::edit_guild_sticker_modal::EditGuildStickerModal;
use super::expression_delete_modal::{ask_to_delete, Deletion};
use crate::confirm_modal::Work;
use crate::messaging::use_near_viewport::{use_near_viewport, NearViewportOptions};
use crate::use_sticker_animation::use_sticker_animation;
use base::tr;
use css::StickerGridItem as styles;
use icons::{PencilIcon, Weight, XIcon};
use state::expressions::guild_sticker::GuildSticker;
use state::expressions::guild_sticker_commands;
use state::slots::{self, StickerMenu};
use state::user::avatar_utils::{get_sticker_url, get_user_avatar_url};
use state::user::nickname_utils;
use state::User;
use std::rc::Rc;
use ui::commands::modal_commands::{self, modal};
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::tooltip::Tooltip;
use view::prelude::*;

/// Of the community `sticker.guild_id`. `on_update`: it was changed or deleted.
#[component]
pub fn StickerGridItem(sticker: Rc<GuildSticker>, can_modify: bool, on_update: Callback) -> Node {
    let (should_animate, interact) = use_sticker_animation(true, None, sticker.animated);
    let near = use_near_viewport(NearViewportOptions {
        remember_key: Some(format!("guild-sticker-tile:{}", sticker.id).into()),
        ..Default::default()
    });
    let is_near = near.is_near_viewport;
    let name = sticker.name.clone();
    let edit = with!((sticker, on_update) move || {
        modal_commands::push(modal(with!((sticker, on_update) move || jsx! {
            <EditGuildStickerModal sticker={sticker.clone()} onUpdate={on_update.clone()} />
        })));
    });
    let delete = with!((sticker) move || {
        let (guild, id) = (sticker.guild_id, sticker.id);
        let delete = with!((on_update) move |purge: bool| -> Work {
            Box::pin(with!((on_update) async move {
                let went_well = guild_sticker_commands::remove(guild, id, purge).await.is_ok();
                if went_well {
                    on_update.run();
                }
                went_well
            }))
        });
        ask_to_delete(Deletion {
            guild,
            title: tr!("Delete sticker"),
            description: tr!("Delete \"{stickerName}\"? Can't be undone.", stickerName = sticker.name.clone()),
            purge_label: tr!("Purge this sticker from storage and CDN"),
            purge_flx: "emoji.stickers.sticker-grid-item.handle-delete.checkbox",
            delete: Callback::new(delete),
        });
    });
    let context_menu = with!((sticker) move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        slots::OPEN_STICKER_MENU.call(StickerMenu { sticker: sticker.clone(), event });
    });
    let author = sticker.user.as_ref().map(User::new).map(|user| {
        let avatar_url = get_user_avatar_url(user.id, user.avatar.as_deref(), false, None);
        let avatar = if is_near {
            jsx! {
                <img src={avatar_url} alt="" className={styles::authorAvatar} data-flx="emoji.stickers.sticker-grid-item.author-avatar" />
            }
        } else {
            jsx! { <div className={styles::authorAvatar} data-flx="emoji.stickers.sticker-grid-item.author-avatar-placeholder" /> }
        };
        jsx! {
            <div className={styles::authorInfo} data-flx="emoji.stickers.sticker-grid-item.author-info">
                {avatar}
                <span className={styles::authorName} data-flx="emoji.stickers.sticker-grid-item.author-name">
                    {nickname_utils::get_display_name(&user)}
                </span>
            </div>
        }
    });
    let url = get_sticker_url(sticker.id, should_animate, Some(sticker.animated), Some(320));
    let (enter, leave) = (interact.clone(), interact.clone());
    let (focus, blur) = (interact.clone(), interact);
    jsx! {
        <div ref={near.node} role="group" className={styles::container} onContextMenu={context_menu}
            onMouseEnter={move || enter.call(true)} onMouseLeave={move || leave.call(false)}
            onFocus={move || focus.call(true)} onBlur={move || blur.call(false)}
            data-flx="emoji.stickers.sticker-grid-item.container.context-menu">
            <div className={styles::stickerWrapper} data-flx="emoji.stickers.sticker-grid-item.sticker-wrapper">
                {is_near.then(|| jsx! {
                    <img src={url} alt={name.clone()} className={styles::stickerImage}
                        data-flx="emoji.stickers.sticker-grid-item.sticker-image" />
                })}
            </div>
            <div className={styles::content} data-flx="emoji.stickers.sticker-grid-item.content">
                <div className={styles::header} data-flx="emoji.stickers.sticker-grid-item.header">
                    <span className={styles::stickerName} data-flx="emoji.stickers.sticker-grid-item.sticker-name">{name.clone()}</span>
                </div>
                {author}
            </div>
            {can_modify.then(|| jsx! {
                <div className={styles::actions} data-flx="emoji.stickers.sticker-grid-item.actions">
                    <Tooltip text={tr!("Edit")}>
                        <FocusRing offset={Offset::all(-2.0)} data-flx="emoji.stickers.sticker-grid-item.focus-ring">
                            <button type="button" onClick={edit} className={styles::actionButton}
                                aria-label={tr!("Edit sticker {stickerName}", stickerName = name.clone())}
                                data-flx="emoji.stickers.sticker-grid-item.action-button.edit">
                                <PencilIcon className={styles::icon} weight={Weight::Bold} data-flx="emoji.stickers.sticker-grid-item.icon" />
                            </button>
                        </FocusRing>
                    </Tooltip>
                    <Tooltip text={tr!("Delete")}>
                        <FocusRing offset={Offset::all(-2.0)} data-flx="emoji.stickers.sticker-grid-item.focus-ring--2">
                            <button type="button" onClick={delete} className={cx![styles::actionButton, styles::deleteButton]}
                                aria-label={tr!("Delete sticker {stickerName}", stickerName = name.clone())}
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
