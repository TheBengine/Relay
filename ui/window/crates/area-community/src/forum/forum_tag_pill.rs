// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/components/ForumTagPill.tsx; what is shared by the forum pages here

use crate::channel::tabs::channel_overview_tab::shared::ForumEmojiRef;
use base::{tr, Id};
use css::Forum as styles;
use icons::SmileyIcon;
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::custom_emoji_image_url::build_custom_emoji_url;
use state::expressions::emoji_utils::get_emoji_url;
use state::expressions::skin_tone_utils::get_skin_toned_surrogate;
use state::slots::{EmojiPick, EMOJI_PICKER};
use std::rc::Rc;
use ui::{Button, ButtonVariant};
use ui_base::floating::Placement;
use ui_base::focus_ring::FocusRing;
use ui_base::popover::{Popout, PopoutRender};
use view::prelude::*;

pub fn forum_emoji_from_picker(emoji: &FlatEmoji) -> ForumEmojiRef {
    match emoji.id {
        Some(id) => ForumEmojiRef { emoji_id: Some(id), emoji_name: None },
        None => ForumEmojiRef { emoji_id: None, emoji_name: Some(get_skin_toned_surrogate(emoji).into()) },
    }
}

#[component]
pub fn ForumEmoji(emoji_id: Option<Id>, emoji_name: Option<Str>) -> Node {
    let url = match (emoji_id, &emoji_name) {
        (Some(id), _) => Some(build_custom_emoji_url(id, false, Some(32))),
        (None, Some(name)) => get_emoji_url(name),
        (None, None) => None,
    };
    let Some(url) = url else { return Node::Empty };
    jsx! {
        <img src={url} alt={emoji_name.unwrap_or_default()} className={styles::emoji} draggable={false} data-flx="forum.forum-tag-pill.forum-emoji.emoji" />
    }
}

/// The names of the parts of an [`EmojiField`].
#[derive(Clone, Copy, PartialEq)]
pub struct EmojiFieldNames {
    pub row: &'static str,
    pub popout: &'static str,
    pub focus_ring: &'static str,
    pub button: &'static str,
    pub smiley: &'static str,
    pub remove: &'static str,
}

/// An emoji that can be picked and taken away again.
#[component]
pub fn EmojiField(value: Option<ForumEmojiRef>, on_change: Callback<Option<ForumEmojiRef>>, names: EmojiFieldNames) -> Node {
    let picked = on_change.clone();
    let picker = Callback::new(move |PopoutRender { on_close, .. }: PopoutRender| {
        let (picked, close) = (picked.clone(), on_close.clone());
        let on_select = Callback::new(move |(emoji, shift): (Rc<FlatEmoji>, bool)| {
            picked.call(Some(forum_emoji_from_picker(&emoji)));
            if !shift {
                close.run();
            }
            true
        });
        EMOJI_PICKER.call(EmojiPick { on_select, on_close, channel: None, as_reaction: false })
    });
    jsx! {
        <div className={styles::settingsRow} data-flx={names.row}>
            <Popout position={Placement::RIGHT_START} render={picker} data-flx={names.popout}>
                <FocusRing offset={-2.0} data-flx={names.focus_ring}>
                    <button type="button" className={styles::emojiPickerButton} aria-label={tr!("Pick an emoji")} data-flx={names.button}>
                        {match &value {
                            Some(emoji) => jsx! { <ForumEmoji emojiId={emoji.emoji_id} emojiName={emoji.emoji_name.clone()} /> },
                            None => jsx! { <SmileyIcon size={20} data-flx={names.smiley} /> },
                        }}
                    </button>
                </FocusRing>
            </Popout>
            {value.is_some().then(|| jsx! {
                <Button small variant={ButtonVariant::Secondary} onClick={move || on_change.call(None)} data-flx={names.remove}>
                    {tr!("Remove")}
                </Button>
            })}
        </div>
    }
}
