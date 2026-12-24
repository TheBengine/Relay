// SPDX-License-Identifier: AGPL-3.0-or-later

pub mod attachment;
pub mod attachment_file;
pub mod attachment_grid_item;
pub mod attachment_layout_grid;
pub mod attachment_mosaic;
pub mod attachment_single_media;
pub mod attachment_utils;
mod csv_attachment_preview_utils;
mod textual_attachment_panels;
pub mod textual_attachment_preview;
mod textual_attachment_preview_footer;
mod textual_attachment_preview_utils;

use base::constants::channel_constants::message_attachment_flags::{CONTAINS_EXPLICIT_MEDIA, IS_SPOILER};
use base::wire::Attachment;
use markdown::render::SpoilerState;
use shared::spoiler_overlay::SpoilerOverlay;
use view::prelude::*;

fn is_spoiler(attachment: &Attachment) -> bool {
    attachment.flags & IS_SPOILER != 0
}

fn is_explicit(attachment: &Attachment) -> bool {
    attachment.nsfw.or(false) || attachment.flags & CONTAINS_EXPLICIT_MEDIA != 0
}

/// `wrapSpoiler`: covers what is inside when it is a spoiler.
pub fn wrap_spoiler(is_spoiler: bool, spoiler: &SpoilerState, class_name: Option<&'static str>, children: Node) -> Node {
    if !is_spoiler {
        return children;
    }
    jsx! {
        <SpoilerOverlay hidden={spoiler.hidden} onReveal={spoiler.reveal.clone()} className={class_name}>{children}</SpoilerOverlay>
    }
}

#[cfg(test)]
mod random_texts;
