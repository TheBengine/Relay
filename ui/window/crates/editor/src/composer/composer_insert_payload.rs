// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/composerOffsets.ts

use super::textarea_segment_manager::MentionSegmentType;
use crate::core::wide::Wide;
use std::rc::Rc;

/// `ComposerInsertPayload`: what is put into the text at one place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComposerInsertPayload {
    Text { text: Wide },
    Mention { mention_type: MentionSegmentType, id: Rc<str>, display: Wide, wire: Wide },
    CustomEmoji { emoji_id: Rc<str>, animated: bool, display: Wide, wire: Wide },
    StandardEmoji { name: Rc<str>, surrogate: Wide, url: Option<Rc<str>>, display: Wide },
}
