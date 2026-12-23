// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/components/emojis/EmojiListItem.tsx

use super::expression_delete_modal::{ask_to_delete, Deletion};
use crate::confirm_modal::Work;
use crate::use_should_animate::{use_should_animate, ShouldAnimateKind};
use base::constants::api_error_codes::api_error_codes as codes;
use base::text::utf16_len;
use base::wire::Emoji;
use base::{tr, Id};
use css::EmojiListItem as styles;
use host::http::Error;
use icons::{Weight, XIcon};
use state::expressions::custom_emoji_image_url::build_custom_emoji_url;
use state::expressions::guild_emoji_commands;
use state::slots::{self, EmojiMenu};
use state::user::avatar_utils::get_user_avatar_url;
use state::user::nickname_utils;
use state::User;
use std::rc::Rc;
use ui::components::form::Input;
use ui::components::inline_edit::InlineEdit;
use ui::dialogs::alerts::show_generic_error_modal;
use ui::i18n::Trans;
use ui::{Button, ButtonVariant};
use ui_base::floating::Placement;
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::popover::{Popout, PopoutRender};
use ui_base::tooltip::Tooltip;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EmojiListLayout {
    List,
    Grid,
}

fn sanitized(name: &str) -> String {
    name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect()
}

fn show_rename_error(error: &Error) {
    let (title, message) = match error.code.as_deref() {
        Some(codes::UNKNOWN_EMOJI) => (
            tr!("This emoji no longer exists"),
            tr!("It may have been deleted. The name was reverted to what it was before."),
        ),
        Some(codes::MISSING_PERMISSIONS | codes::MISSING_ACCESS) => (
            tr!("You can't rename this emoji"),
            tr!("You don't have permission to rename this emoji. The name was reverted to what it was before."),
        ),
        Some(codes::RATE_LIMITED) => {
            (tr!("You're going too fast"), tr!("Please wait a moment and try renaming again."))
        }
        _ => (
            tr!("Couldn't rename this emoji"),
            tr!("The name was reverted to what it was before. Please try again in a moment."),
        ),
    };
    show_generic_error_modal(Some(title), message);
}

fn show_delete_error(error: &Error) {
    let (title, message) = match error.code.as_deref() {
        Some(codes::UNKNOWN_EMOJI) => {
            (tr!("This emoji no longer exists"), tr!("It looks like it was already deleted."))
        }
        Some(codes::MISSING_PERMISSIONS | codes::MISSING_ACCESS) => {
            (tr!("You can't delete this emoji"), tr!("You don't have permission to delete this emoji."))
        }
        Some(codes::RATE_LIMITED) => {
            (tr!("You're going too fast"), tr!("Please wait a moment and try deleting again."))
        }
        _ => (tr!("Couldn't delete this emoji"), tr!("Something went wrong. Please try again in a moment.")),
    };
    show_generic_error_modal(Some(title), message);
}

#[component]
fn EmojiRenamePopoutContent(initial_name: Str, on_save: Callback<String, Work>, on_close: Callback) -> Node {
    let draft = use_state(|| initial_name.to_string());
    let is_saving = use_state(|| false);
    let input = use_ref(|| None::<HtmlElement>);
    use_effect((), move || {
        view::next_frame(move || {
            if let Some(input) = input.get() {
                let _ = input.focus();
            }
        });
    });
    let clean = sanitized(&draft.get());
    let is_valid = (2..=32).contains(&clean.len());
    let submit = with!((on_close) move |event: AnyEvent| {
        event.prevent_default();
        if !is_valid || is_saving.get() {
            return;
        }
        is_saving.set(true);
        let saved = on_save.call(clean.clone());
        view::spawn(with!((on_close) async move {
            if saved.await {
                on_close.run();
            }
            is_saving.set(false);
        }));
    });
    let change = move |event: AnyEvent| {
        let value = event.value();
        let next = sanitized(&value);
        let removed = (utf16_len(&value) - next.len()) as u32;
        let field = input.get().and_then(|input| input.dyn_into::<web::HtmlInputElement>().ok());
        let selection = field.as_ref().and_then(|field| field.selection_start().ok()?.zip(field.selection_end().ok()?));
        draft.set(next);
        if let Some((field, (start, end))) = field.zip(selection) {
            view::next_frame(move || {
                let _ = field.set_selection_range(start.saturating_sub(removed), end.saturating_sub(removed));
            });
        }
    };
    let cancel = with!((initial_name, on_close) move || {
        draft.set(initial_name.to_string());
        on_close.run();
    });
    jsx! {
        <form className={styles::renamePopout} onSubmit={submit}
            data-flx="emoji.emojis.emoji-list-item.emoji-rename-popout-content.rename-popout.prevent-default">
            <div className={styles::renamePopoutHeader}
                data-flx="emoji.emojis.emoji-list-item.emoji-rename-popout-content.rename-popout-header">
                <span className={styles::renamePopoutTitle}
                    data-flx="emoji.emojis.emoji-list-item.emoji-rename-popout-content.rename-popout-title">
                    <Trans>{tr!("Rename emoji")}</Trans>
                </span>
                <span className={styles::renamePopoutHint}
                    data-flx="emoji.emojis.emoji-list-item.emoji-rename-popout-content.rename-popout-hint">
                    <Trans>{tr!("2 to 32 characters, using only letters, numbers, and underscores.")}</Trans>
                </span>
            </div>
            <Input autoFocus={true} ref={input} value={draft.get()} onChange={change} maxLength={32} placeholder={tr!("Emoji name")}
                data-flx="emoji.emojis.emoji-list-item.emoji-rename-popout-content.input" />
            <div className={styles::renamePopoutActions}
                data-flx="emoji.emojis.emoji-list-item.emoji-rename-popout-content.rename-popout-actions">
                <Button variant={ButtonVariant::Secondary} type="button" small={true} onClick={cancel}
                    data-flx="emoji.emojis.emoji-list-item.emoji-rename-popout-content.button.set-draft">
                    <Trans>{tr!("Cancel")}</Trans>
                </Button>
                <Button variant={ButtonVariant::Primary} type="submit" small={true} disabled={!is_valid || is_saving.get()}
                    submitting={is_saving.get()} data-flx="emoji.emojis.emoji-list-item.emoji-rename-popout-content.button.submit">
                    <Trans>{tr!("Save")}</Trans>
                </Button>
            </div>
        </form>
    }
}

#[component]
pub fn EmojiListHeader() -> Node {
    jsx! {
        <div className={styles::header} data-flx="emoji.emojis.emoji-list-item.emoji-list-header.header">
            <div className={styles::headerCell} data-flx="emoji.emojis.emoji-list-item.emoji-list-header.header-cell">
                <Trans>{tr!("Emoji")}</Trans>
            </div>
            <div className={styles::headerCell} data-flx="emoji.emojis.emoji-list-item.emoji-list-header.header-cell--2">
                <Trans>{tr!("Name")}</Trans>
            </div>
            <div className={styles::headerCell} data-flx="emoji.emojis.emoji-list-item.emoji-list-header.header-cell--3">
                <Trans>{tr!("Uploaded by")}</Trans>
            </div>
        </div>
    }
}

/// `on_rename` is called at once, and again with the old name when the server refuses.
#[component]
pub fn EmojiListItem(
    guild_id: Id,
    emoji: Rc<Emoji>,
    #[default(EmojiListLayout::List)] layout: EmojiListLayout,
    can_modify: bool,
    on_rename: Callback<(Id, Str)>,
    on_remove: Callback<Id>,
) -> Node {
    let name_button = use_ref(|| None::<HtmlElement>);
    let should_animate = use_should_animate(ShouldAnimateKind::Emoji, emoji.animated, false, false);
    let user = emoji.user.value().map(User::new);
    let avatar_url = user.as_ref().map(|user| get_user_avatar_url(user.id, user.avatar.as_deref(), false, None));
    let uploader = user.as_ref().map(nickname_utils::get_display_name).zip(avatar_url);
    let id = emoji.id;
    let save = Callback::new(with!((emoji) move |name: String| -> Work {
        let name = Str::from(sanitized(&name));
        let previous = emoji.name.clone();
        if name == previous {
            return Box::pin(async { true });
        }
        on_rename.call((id, name.clone()));
        Box::pin(with!((on_rename) async move {
            let Err(error) = guild_emoji_commands::update(guild_id, id, &name).await else { return true };
            on_rename.call((id, previous));
            show_rename_error(&error);
            false
        }))
    }));
    let delete = with!((emoji) move || {
        let delete = with!((on_remove) move |purge: bool| -> Work {
            Box::pin(with!((on_remove) async move {
                if let Err(error) = guild_emoji_commands::remove(guild_id, id, purge).await {
                    show_delete_error(&error);
                    return false;
                }
                on_remove.call(id);
                true
            }))
        });
        ask_to_delete(Deletion {
            guild: guild_id,
            title: tr!("Delete emoji"),
            description: tr!("Delete :{emojiName}:? Can't be undone.", emojiName = emoji.name.clone()),
            purge_label: tr!("Purge this emoji from storage and CDN"),
            purge_flx: "emoji.emojis.emoji-list-item.handle-delete.checkbox",
            delete: Callback::new(delete),
        });
    });
    let context_menu = with!((emoji) move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        slots::EMOJI_MENU.call(EmojiMenu {
            emoji: id.to_string().into(),
            name: emoji.name.clone(),
            animated: emoji.animated,
            guild: Some(guild_id),
            channel: None,
            message: None,
            event,
            extra: None,
        });
    });
    let url = build_custom_emoji_url(id, should_animate && emoji.animated, None);
    let shown_name = || -> Node {
        jsx! { <>":" {emoji.name.clone()} ":"</> }
    };
    let delete_button = |class: String, flx: [&'static str; 3]| {
        let [ring_flx, button_flx, icon_flx] = flx;
        can_modify.then(|| jsx! {
            <Tooltip text={tr!("Delete")}>
                <FocusRing offset={Offset::all(-2.0)} data-flx={ring_flx}>
                    <button type="button" onClick={delete.clone()} className={class}
                        aria-label={tr!("Delete emoji {emojiName}", emojiName = emoji.name.clone())} data-flx={button_flx}>
                        <XIcon className={styles::deleteIcon} weight={Weight::Bold} data-flx={icon_flx} />
                    </button>
                </FocusRing>
            </Tooltip>
        })
    };
    if layout == EmojiListLayout::Grid {
        let render = with!((emoji, save) move |popout: PopoutRender| jsx! {
            <EmojiRenamePopoutContent initialName={emoji.name.clone()} onSave={save.clone()} onClose={popout.on_close} />
        });
        let name = if can_modify {
            jsx! {
                <Popout position={Placement::BOTTOM} offsetMainAxis={8.0} offsetCrossAxis={0.0}
                    returnFocusRef={ElementRef::from(name_button)} render={render}>
                    <button type="button" ref={name_button} className={styles::gridNameButton}
                        aria-label={tr!("Rename :{emojiName}:", emojiName = emoji.name.clone())}
                        data-flx="emoji.emojis.emoji-list-item.grid-name-button">
                        <span className={styles::gridNameText} data-flx="emoji.emojis.emoji-list-item.grid-name-text">
                            {shown_name()}
                        </span>
                    </button>
                </Popout>
            }
        } else {
            jsx! {
                <span className={styles::gridNameText} data-flx="emoji.emojis.emoji-list-item.grid-name-text--2">{shown_name()}</span>
            }
        };
        return jsx! {
            <div className={cx![styles::cardWrapper, styles::gridCardWrapper]} onContextMenu={context_menu}
                data-flx="emoji.emojis.emoji-list-item.card-wrapper.context-menu">
                <div className={cx![styles::card, styles::gridCard]} data-flx="emoji.emojis.emoji-list-item.card">
                    <div className={styles::gridEmojiWrapper} data-flx="emoji.emojis.emoji-list-item.grid-emoji-wrapper">
                        <img src={url} alt={emoji.name.clone()} className={styles::gridEmojiImage}
                            data-flx="emoji.emojis.emoji-list-item.grid-emoji-image" />
                        {uploader.map(|(name, avatar)| jsx! {
                            <Tooltip text={name}>
                                <img src={avatar} alt="" className={styles::gridAvatar}
                                    data-flx="emoji.emojis.emoji-list-item.grid-avatar" />
                            </Tooltip>
                        })}
                    </div>
                    <div className={styles::gridName} data-flx="emoji.emojis.emoji-list-item.grid-name">{name}</div>
                </div>
                {delete_button(cx![styles::deleteButton, styles::deleteButtonFloating].to_string(), [
                    "emoji.emojis.emoji-list-item.focus-ring",
                    "emoji.emojis.emoji-list-item.delete-button",
                    "emoji.emojis.emoji-list-item.delete-icon",
                ])}
            </div>
        };
    }
    let name = if can_modify {
        let validation_error = |name: String| match sanitized(&name).len() {
            0 | 1 => Some(tr!("Emoji name must be at least 2 characters long")),
            2..=32 => None,
            _ => Some(tr!("Emoji name must be at most 32 characters long")),
        };
        let save = with!((save) move |name: String| {
            let saved = save.call(name);
            ui::utils::work(async move { let _ = saved.await; })
        });
        jsx! {
            <InlineEdit value={emoji.name.clone()} onSave={save} getValidationError={validation_error} prefix=":" suffix=":"
                maxLength={32} width="100%" className={styles::nameInlineEdit} inputClassName={styles::nameInlineEditInput}
                buttonClassName={styles::nameInlineEditButton} />
        }
    } else {
        jsx! {
            <span className={styles::nameInlineEdit} data-flx="emoji.emojis.emoji-list-item.name-inline-edit--2">{shown_name()}</span>
        }
    };
    let uploader = match uploader {
        Some((name, avatar)) => jsx! {
            <>
                <img src={avatar} alt="" className={styles::avatar} data-flx="emoji.emojis.emoji-list-item.avatar" />
                <span className={styles::username} data-flx="emoji.emojis.emoji-list-item.username">{name}</span>
            </>
        },
        None => jsx! {
            <span className={styles::unknownUser} data-flx="emoji.emojis.emoji-list-item.unknown-user">
                <Trans>{tr!("Unknown")}</Trans>
            </span>
        },
    };
    jsx! {
        <div className={cx![styles::cardWrapper, styles::listCardWrapper]} onContextMenu={context_menu}
            data-flx="emoji.emojis.emoji-list-item.card-wrapper.context-menu--2">
            <div className={cx![styles::card, styles::listCard]} data-flx="emoji.emojis.emoji-list-item.card--2">
                <div className={styles::listEmoji} data-flx="emoji.emojis.emoji-list-item.list-emoji">
                    <img src={url} alt={emoji.name.clone()} className={styles::listEmojiImage}
                        data-flx="emoji.emojis.emoji-list-item.list-emoji-image" />
                </div>
                <div className={styles::listName} data-flx="emoji.emojis.emoji-list-item.list-name">{name}</div>
                <div className={styles::listUploader} data-flx="emoji.emojis.emoji-list-item.list-uploader">{uploader}</div>
            </div>
            {delete_button(styles::deleteButton.to_string(), [
                "emoji.emojis.emoji-list-item.focus-ring--2",
                "emoji.emojis.emoji-list-item.delete-button--2",
                "emoji.emojis.emoji-list-item.delete-icon--2",
            ])}
        </div>
    }
}
