// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/attachments/AttachmentMosaic.tsx. Nothing Relay keeps runs
// out, so the line about that is left out.

use super::attachment_layout_grid::AttachmentLayoutGrid;
use super::attachment_single_media::{media_constraint_style, AttachmentSingleMedia};
use super::attachment_utils::is_media_attachment;
use super::is_explicit;
use crate::media::use_mature_media::is_sensitive_media_blocked;
use crate::place::MediaPlace;
use base::wire::Attachment;
use css::AttachmentMosaic as styles;
use std::rc::Rc;
use view::prelude::*;

/// The pictures and videos of a message.
#[component]
pub fn AttachmentMosaic(attachments: Rc<[Attachment]>, place: MediaPlace) -> Node {
    let blocks_all = is_sensitive_media_blocked(false, place.channel_id());
    let blocks_flagged = is_sensitive_media_blocked(true, place.channel_id());
    let shown = attachments.iter().filter(|one| {
        is_media_attachment(one) && !(if is_explicit(one) { blocks_flagged } else { blocks_all })
    });
    let shown: Rc<[Attachment]> = shown.cloned().collect();
    if shown.is_empty() {
        return Node::default();
    }
    jsx! {
        <div
            className={styles::mosaicContainerWrapper}
            style={media_constraint_style()}
            data-flx="channel.embeds.attachments.attachment-mosaic.attachment-mosaic-component.mosaic-container-wrapper"
        >
            <div
                className={styles::mosaicContainer}
                data-flx="channel.embeds.attachments.attachment-mosaic.attachment-mosaic-component.mosaic-container"
            >
                {if shown.len() == 1 {
                    jsx! { <AttachmentSingleMedia mediaAttachments={shown} place={place} /> }
                } else {
                    jsx! { <AttachmentLayoutGrid attachments={shown} place={place} /> }
                }}
            </div>
        </div>
    }
}
