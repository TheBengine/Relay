// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/components/ForumTagPill.tsx

use base::unicode_emojis::unicode_emojis;
use base::{tr, wire, Id, Str};
use css::Forum as styles;
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use state::expressions::emoji_utils;
use state::messaging::media_proxy_utils::set_path_query_params;
use state::user::avatar_utils;
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

#[component]
pub fn ForumEmoji(id: Option<Id>, name: Option<Str>) -> Node {
    // The source asks, although these emojis are never known to move.
    use_should_animate(ShouldAnimateKind::Emoji, false, false, false);
    let url = match (id, &name) {
        (Some(id), _) => Some(set_path_query_params(&avatar_utils::get_emoji_url(id, false, None), &[("size", Some("32".into()))])),
        (None, Some(name)) => emoji_utils::get_emoji_url(&unicode_emojis().normalize_name_to_surrogate(name)),
        (None, None) => None,
    };
    let Some(url) = url else { return Node::Empty };
    jsx! { <img src={url} alt={name.unwrap_or_default()} className={styles::emoji} draggable={false} data-flx="forum.forum-tag-pill.forum-emoji.emoji" /> }
}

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
