// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/components/emojis/EmojiListItem.tsx
//
// Nothing sets the grid layout, and Relay has no purging, so both are left out.

use crate::said;
use base::constants::api_error_codes::api_error_codes as codes;
use base::wire::Emoji;
use base::{tr, Id};
use css::EmojiListItem as styles;
use host::http::Error;
use icons::{Weight, XIcon};
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use state::expressions::custom_emoji_image_url::build_custom_emoji_url;
use state::expressions::guild_emoji_commands;
use state::slots::{EmojiMenu, EMOJI_MENU};
use state::user::{avatar_utils, nickname_utils};
use state::User;
use ui::commands::modal_commands;
use ui::components::inline_edit::InlineEdit;
use ui::dialogs::alerts::{show_generic_error_modal, show_generic_error_modal_later};
use ui::dialogs::ConfirmModal;
use ui::ButtonVariant;
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

const EMOJI_NAME_MAX_LENGTH: usize = 32;

/// Which of the known refusals this is.
#[derive(Clone, Copy)]
enum Refused {
    Gone,
    NotAllowed,
    TooFast,
    Other,
}

fn refused(error: &Error) -> Refused {
    if error.has_code(codes::UNKNOWN_EMOJI) {
        Refused::Gone
    } else if error.has_code(codes::MISSING_PERMISSIONS) || error.has_code(codes::MISSING_ACCESS) {
        Refused::NotAllowed
    } else if error.has_code(codes::RATE_LIMITED) {
        Refused::TooFast
    } else {
        Refused::Other
    }
}

fn show_rename_error(error: &Error) {
    let (title, message) = match refused(error) {
        Refused::Gone => (tr!("This emoji no longer exists"), tr!("It may have been deleted. The name was reverted to what it was before.")),
        Refused::NotAllowed => (
            tr!("You can't rename this emoji"),
            tr!("You don't have permission to rename this emoji. The name was reverted to what it was before."),
        ),
        Refused::TooFast => (tr!("You're going too fast"), tr!("Please wait a moment and try renaming again.")),
        Refused::Other => (tr!("Couldn't rename this emoji"), tr!("The name was reverted to what it was before. Please try again in a moment.")),
    };
    show_generic_error_modal(Some(title), message);
}

fn show_delete_error(error: &Error) {
    let (title, message) = match refused(error) {
        Refused::Gone => (tr!("This emoji no longer exists"), tr!("It looks like it was already deleted.")),
        Refused::NotAllowed => (tr!("You can't delete this emoji"), tr!("You don't have permission to delete this emoji.")),
        Refused::TooFast => (tr!("You're going too fast"), tr!("Please wait a moment and try deleting again.")),
        Refused::Other => (tr!("Couldn't delete this emoji"), tr!("Something went wrong. Please try again in a moment.")),
    };
    show_generic_error_modal_later(Some(title), message);
}

fn sanitized(name: &str) -> String {
    name.chars().filter(|letter| letter.is_ascii_alphanumeric() || *letter == '_').collect()
}

fn name_error(name: &str) -> Option<Str> {
    match sanitized(name).len() {
        0 | 1 => Some(tr!("Emoji name must be at least 2 characters long")),
        2..=EMOJI_NAME_MAX_LENGTH => None,
        _ => Some(tr!("Emoji name must be at most 32 characters long")),
    }
}

/// Asks first; `removed` runs once it is gone.
fn delete_emoji(guild_id: Id, id: Id, name: Str, removed: Callback) {
    let run = Callback::new(move |_: bool| {
        let removed = removed.clone();
        ui::utils::work(async move {
            match guild_emoji_commands::remove(guild_id, id, false).await {
                Ok(()) => removed.run(),
                Err(error) => show_delete_error(&error),
            }
        })
    });
    modal_commands::push(move || jsx! {
        <ConfirmModal title={tr!("Delete emoji")} description={tr!("Delete :{emojiName}:? Can't be undone.", emojiName = name.clone())}
            primaryText={tr!("Delete")} primaryVariant={ButtonVariant::Danger} onPrimary={run.clone()} />
    });
}

pub fn emoji_list_header() -> Node {
    let cell = |data_flx: &'static str, text: Str| jsx! { <div className={styles::headerCell} data-flx={data_flx}>{said(text)}</div> };
    jsx! {
        <div className={styles::header} data-flx="emoji.emojis.emoji-list-item.emoji-list-header.header">
            {cell("emoji.emojis.emoji-list-item.emoji-list-header.header-cell", tr!("Emoji"))}
            {cell("emoji.emojis.emoji-list-item.emoji-list-header.header-cell--2", tr!("Name"))}
            {cell("emoji.emojis.emoji-list-item.emoji-list-header.header-cell--3", tr!("Uploaded by"))}
        </div>
    }
}

/// `on_rename` changes the name in the list, before the server has answered and back again when it refuses.
#[component]
pub fn EmojiListItem(guild_id: Id, emoji: Emoji, can_modify: bool, on_rename: Callback<(Id, Str)>, on_remove: Callback<Id>) -> Node {
    let id = emoji.id;
    let name = emoji.name.clone();
    let url = build_custom_emoji_url(id, use_should_animate(ShouldAnimateKind::Emoji, emoji.animated, false, false), None);
    let save = with!((name) move |written: String| {
        let (next, before, on_rename) = (Str::from(sanitized(&written)), name.clone(), on_rename.clone());
        ui::utils::work(async move {
            if next == before {
                return;
            }
            on_rename.call((id, next.clone()));
            if let Err(error) = guild_emoji_commands::update(guild_id, id, &next).await {
                on_rename.call((id, before));
                show_rename_error(&error);
            }
        })
    });
    let delete = with!((name) move || {
        let on_remove = on_remove.clone();
        delete_emoji(guild_id, id, name.clone(), Callback::new(move |()| on_remove.call(id)));
    });
    let open_menu = with!((name) move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        EMOJI_MENU.call(EmojiMenu {
            emoji: id.to_string().into(),
            name: name.clone(),
            animated: emoji.animated,
            guild: Some(guild_id),
            channel: None,
            message: None,
            event,
        });
    });
    let uploader = match emoji.user.value() {
        Some(user) => jsx! {
            <>
                <img src={avatar_utils::get_user_avatar_url(user.id, user.avatar.value().map(|avatar| &**avatar), false, None)} alt="" className={styles::avatar}
                    data-flx="emoji.emojis.emoji-list-item.avatar" />
                <span className={styles::username} data-flx="emoji.emojis.emoji-list-item.username">
                    {nickname_utils::get_display_name(&User::new(user))}
                </span>
            </>
        },
        None => jsx! {
            <span className={styles::unknownUser} data-flx="emoji.emojis.emoji-list-item.unknown-user">{said(tr!("Unknown"))}</span>
        },
    };
    jsx! {
        <div className={cx![styles::cardWrapper, styles::listCardWrapper]} onContextMenu={open_menu}
            data-flx="emoji.emojis.emoji-list-item.card-wrapper.context-menu--2">
            <div className={cx![styles::card, styles::listCard]} data-flx="emoji.emojis.emoji-list-item.card--2">
                <div className={styles::listEmoji} data-flx="emoji.emojis.emoji-list-item.list-emoji">
                    <img src={url} alt={&name} className={styles::listEmojiImage} data-flx="emoji.emojis.emoji-list-item.list-emoji-image" />
                </div>
                <div className={styles::listName} data-flx="emoji.emojis.emoji-list-item.list-name">
                    {match can_modify {
                        true => jsx! {
                            <InlineEdit value={&name} onSave={save} getValidationError={|name: String| name_error(&name)} prefix=":" suffix=":"
                                maxLength={EMOJI_NAME_MAX_LENGTH} width="100%" className={styles::nameInlineEdit}
                                inputClassName={styles::nameInlineEditInput} buttonClassName={styles::nameInlineEditButton} />
                        },
                        false => jsx! {
                            <span className={styles::nameInlineEdit} data-flx="emoji.emojis.emoji-list-item.name-inline-edit--2">{":"}{&name}{":"}</span>
                        },
                    }}
                </div>
                <div className={styles::listUploader} data-flx="emoji.emojis.emoji-list-item.list-uploader">{uploader}</div>
            </div>
            {can_modify.then(|| jsx! {
                <Tooltip text={tr!("Delete")}>
                    <FocusRing offset={-2.0} data-flx="emoji.emojis.emoji-list-item.focus-ring--2">
                        <button type="button" onClick={delete} className={styles::deleteButton}
                            aria-label={tr!("Delete emoji {emojiName}", emojiName = name)} data-flx="emoji.emojis.emoji-list-item.delete-button--2">
                            <XIcon className={styles::deleteIcon} weight={Weight::Bold} data-flx="emoji.emojis.emoji-list-item.delete-icon--2" />
                        </button>
                    </FocusRing>
                </Tooltip>
            })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_count_only_what_is_kept() {
        assert!(name_error("a-").is_some());
        assert!(name_error("a b").is_none());
        assert!(name_error(&"x".repeat(33)).is_some());
    }
}
