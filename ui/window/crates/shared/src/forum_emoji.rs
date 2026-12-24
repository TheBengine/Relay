// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/components/ForumTagPill.tsx

use crate::use_should_animate::{use_should_animate, ShouldAnimateKind};
use base::unicode_emojis::unicode_emojis;
use base::Id;
use css::Forum as styles;
use state::expressions::emoji_utils;
use state::messaging::media_proxy_utils::set_path_query_params;
use state::user::avatar_utils;
use view::prelude::*;

/// The emoji of a forum's tag or of its reaction.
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
