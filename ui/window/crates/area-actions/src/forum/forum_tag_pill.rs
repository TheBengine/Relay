// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/components/ForumTagPill.tsx

use shared::forum_emoji::ForumEmoji;
use base::{tr, wire};
use css::Forum as styles;
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

#[component]
pub fn ForumTagPill(tag: wire::ForumTag, selected: bool, disabled: bool, on_click: Option<Callback>) -> Node {
    let content = jsx! {
        <>
            <ForumEmoji id={tag.emoji_id.cloned()} name={tag.emoji_name.cloned()} />
            <span className={styles::tagName} data-flx="forum.forum-tag-pill.tag-name">{&tag.name}</span>
        </>
    };
    let Some(on_click) = on_click else {
        return jsx! { <span className={styles::tag} data-flx="forum.forum-tag-pill.tag">{content}</span> };
    };
    let button = jsx! {
        <FocusRing offset={-2.0} data-flx="forum.forum-tag-pill.focus-ring">
            <button
                type="button"
                className={cx![styles::tag, styles::tagButton, (selected, styles::tagSelected)]}
                aria-pressed={selected}
                disabled={disabled}
                onClick={move || on_click.run()}
                data-flx="forum.forum-tag-pill.tag.click.button"
            >
                {content}
            </button>
        </FocusRing>
    };
    if !tag.moderated {
        return button;
    }
    jsx! { <Tooltip text={tr!("Only moderators can apply this tag.")} data-flx="forum.forum-tag-pill.tooltip">{button}</Tooltip> }
}
