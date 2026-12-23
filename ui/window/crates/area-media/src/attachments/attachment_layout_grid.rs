// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/attachments/AttachmentLayoutGrid.tsx

use super::attachment_grid_item::AttachmentGridItem;
use crate::place::MediaPlace;
use base::wire::Attachment;
use css::AttachmentLayoutGrid as styles;
use std::ops::Range;
use std::rc::Rc;
use view::prelude::*;

/// Two to ten pictures as one block.
#[component]
pub fn AttachmentLayoutGrid(attachments: Rc<[Attachment]>, place: MediaPlace) -> Node {
    let count = attachments.len();
    let items = |range: Range<usize>| -> Vec<Node> {
        let shown = attachments.iter().enumerate().skip(range.start).take(range.len());
        shown.map(|(index, one)| jsx! {
            <AttachmentGridItem key={one.id} index={index} mediaAttachments={attachments.clone()} place={place.clone()} />
        }).collect()
    };
    let class = match count {
        7 => return jsx! {
            <div className={styles::sevenImageContainer} data-flx="channel.embeds.attachments.attachment-layout-grid.seven-image-container">
                <div className={styles::sevenHero} data-flx="channel.embeds.attachments.attachment-layout-grid.seven-hero">{items(0..1)}</div>
                <div className={styles::sevenGrid} data-flx="channel.embeds.attachments.attachment-layout-grid.seven-grid">{items(1..7)}</div>
            </div>
        },
        8 => return jsx! {
            <div className={styles::eightImageContainer} data-flx="channel.embeds.attachments.attachment-layout-grid.eight-image-container">
                <div className={styles::eightTopRow} data-flx="channel.embeds.attachments.attachment-layout-grid.eight-top-row">{items(0..2)}</div>
                <div className={styles::eightBottomGrid} data-flx="channel.embeds.attachments.attachment-layout-grid.eight-bottom-grid">
                    {items(2..8)}
                </div>
            </div>
        },
        10 => return jsx! {
            <div className={styles::tenImageContainer} data-flx="channel.embeds.attachments.attachment-layout-grid.ten-image-container">
                <div className={styles::tenHero} data-flx="channel.embeds.attachments.attachment-layout-grid.ten-hero">{items(0..1)}</div>
                <div className={styles::tenGrid} data-flx="channel.embeds.attachments.attachment-layout-grid.ten-grid">{items(1..10)}</div>
            </div>
        },
        2 => styles::twoImageGrid,
        3 => styles::threeImageGrid,
        5 => styles::fiveImageGrid,
        6 => styles::sixImageGrid,
        9 => styles::nineImageGrid,
        _ => styles::fourImageGrid,
    };
    jsx! { <div className={class} data-flx="channel.embeds.attachments.attachment-layout-grid.div">{items(0..count)}</div> }
}
