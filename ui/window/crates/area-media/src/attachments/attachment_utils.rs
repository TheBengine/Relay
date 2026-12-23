// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageAttachmentUtils.ts

use base::wire::Attachment;
use ui::utils::dimension_utils::MediaDimensions;

pub const ATTACHMENT_CARD_WIDTH: f64 = 400.0;
const TILE_GAP: f64 = 4.0;

pub fn is_type(attachment: &Attachment, kind: &str) -> bool {
    attachment.content_type.value().is_some_and(|known| known.starts_with(kind))
}

/// Its own size, when it is known.
pub fn natural_size(attachment: &Attachment) -> Option<MediaDimensions> {
    let (width, height) = (attachment.width.or(0), attachment.height.or(0));
    (width > 0 && height > 0).then(|| MediaDimensions { width: width.into(), height: height.into() })
}

pub fn is_media_attachment(attachment: &Attachment) -> bool {
    natural_size(attachment).is_some() && (is_type(attachment, "image/") || is_type(attachment, "video/"))
}

/// Where the picture at `index` of `count` stands: columns of the row, how many of them it takes, its form.
fn tile_slot(count: usize, index: usize) -> (u8, u8, (u8, u8)) {
    match (count, index) {
        (2, _) => (2, 1, (1, 1)),
        (3, 0) => (3, 2, (1, 1)),
        (3 | 6 | 9, _) => (3, 1, (1, 1)),
        (5, 0..=1) => (6, 3, (3, 2)),
        (5, _) => (6, 2, (1, 1)),
        (7 | 10, 0) => (1, 1, (16, 9)),
        (8, 0..=1) => (2, 1, (3, 2)),
        (7 | 8 | 10, _) => (3, 1, (1, 1)),
        _ => (2, 1, (3, 2)),
    }
}

/// The size of a tile, and its `aspect-ratio`.
pub fn mosaic_tile_box(count: usize, index: usize, mosaic_width: f64) -> (MediaDimensions, String) {
    let (columns, span, form) = tile_slot(count, index);
    let (columns, span) = (f64::from(columns), f64::from(span));
    let track = (mosaic_width - (columns - 1.0) * TILE_GAP) / columns;
    let width = (track * span + (span - 1.0) * TILE_GAP).max(1.0);
    let height = (width * f64::from(form.1) / f64::from(form.0)).max(1.0);
    (MediaDimensions { width, height }, format!("{} / {}", form.0, form.1))
}
