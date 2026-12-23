// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/nodes/ComposerMentionPill.tsx, ComposerCustomEmoji.tsx and ComposerStandardEmoji.tsx

//! Mentions and emoji are drawn by whoever knows users, channels and pictures: the composer
//! around the field gives the drawing in a context. Without one the display text stands there.

use crate::composer::textarea_segment_manager::MentionSegmentType;
use css::ComposerInline as styles;
use std::rc::Rc;
use view::prelude::*;

#[derive(Clone, Debug, PartialEq)]
pub struct MentionPill {
    pub mention_type: MentionSegmentType,
    pub mention_id: Rc<str>,
    pub display: Str,
}
#[derive(Clone, Debug, PartialEq)]
pub struct CustomEmojiPill {
    pub emoji_id: Rc<str>,
    pub animated: bool,
    pub display: Str,
}
#[derive(Clone, Debug, PartialEq)]
pub struct StandardEmojiPill {
    pub surrogate: Str,
    pub url: Option<Rc<str>>,
    pub display: Str,
}

#[derive(Clone, Default, PartialEq)]
pub struct ComposerPills {
    pub mention: Option<Callback<MentionPill, Node>>,
    pub custom_emoji: Option<Callback<CustomEmojiPill, Node>>,
    pub standard_emoji: Option<Callback<StandardEmojiPill, Node>>,
}
pub static COMPOSER_PILLS: Context<ComposerPills> = Context::new(ComposerPills::default);
/// `ComposerMentionContext.plainText`
pub static COMPOSER_PLAIN_TEXT: Context<bool> = Context::new(|| false);

fn plain(display: &Str) -> Node {
    jsx! {
        <span className={styles::plainText} contentEditable="false"
            data-flx="lexical.composer.nodes.composer-mention-pill.plain-text">{display}</span>
    }
}

macro_rules! pill {
    ($name:ident, $pill:ty, $field:ident) => {
        #[component]
        pub(super) fn $name(pill: $pill) -> Node {
            let draw = use_context(&COMPOSER_PILLS).$field;
            match draw.filter(|_| !use_context(&COMPOSER_PLAIN_TEXT)) {
                Some(draw) => draw.call(pill),
                None => plain(&pill.display),
            }
        }
    };
}
pill!(ComposerMentionPill, MentionPill, mention);
pill!(ComposerCustomEmoji, CustomEmojiPill, custom_emoji);
pill!(ComposerStandardEmoji, StandardEmojiPill, standard_emoji);
