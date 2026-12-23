// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelAttachmentArea.tsx

//! Staying at the bottom when the files come or go is in `use_composer_boundary`.

use super::sortable_attachment_item::{AttachmentDragItem, AttachmentDropResult, SortableAttachmentItem};
use css::ChannelAttachmentArea as styles;
use state::messaging::composer_key::ComposerKey;
use state::messaging::upload::{cloud_upload, CloudAttachment};
use std::rc::Rc;
use ui_base::dnd::{use_drag_auto_scroll, DragAutoScrollAxis, RelativePosition};
use ui_base::scroller::{use_scroller, ScrollAxis, Scroller};
use view::prelude::*;

/// Where the files stand after one was dropped; `None` when it stays where it is.
fn moved(files: &[Rc<CloudAttachment>], source: u64, target: u64, position: RelativePosition) -> Option<Vec<Rc<CloudAttachment>>> {
    let at = |id: u64| files.iter().position(|file| file.id == id);
    let (old, target) = (at(source).filter(|_| source != target)?, at(target)?);
    let after = position == RelativePosition::After;
    let mut index = if after { target + 1 } else { target };
    if old < target && after {
        index -= 1;
    }
    let mut files = files.to_vec();
    let file = files.remove(old);
    files.insert(index.min(files.len()), file);
    Some(files)
}

#[component]
pub fn ChannelAttachmentArea(composer_key: ComposerKey) -> Node {
    let attachments = cloud_upload().get_textarea_attachments(&composer_key);
    let is_dragging = use_state(|| false);
    let scroller = use_scroller();
    let get_scroll_element = use_callback((), with!((scroller) move |()| scroller.viewport()));
    use_drag_auto_scroll(is_dragging.get(), DragAutoScrollAxis::Horizontal, get_scroll_element);
    let on_drop = use_latest(with!((composer_key) move |(item, result): (AttachmentDragItem, AttachmentDropResult)| {
        let files = rx::untracked(|| cloud_upload().get_textarea_attachments(&composer_key));
        if let Some(files) = moved(&files, item.id, result.target_id, result.position) {
            cloud_upload().reorder_attachments(&composer_key, &files);
        }
    }));
    let on_drag_state_change = use_callback((), move |dragged: bool| is_dragging.set(dragged));
    if attachments.is_empty() {
        return Node::Empty;
    }
    let is_sorting_list = is_dragging.get();
    let items = attachments.iter().map(|attachment| jsx! {
        <SortableAttachmentItem key={attachment.id} attachment={attachment.clone()} composer_key={composer_key.clone()}
            is_sorting_list={is_sorting_list} on_attachment_drop={on_drop.clone()}
            on_drag_state_change={on_drag_state_change.clone()} />
    });
    jsx! { <>
        <Scroller handle={scroller} key="channel-attachment-scroller" orientation={ScrollAxis::Horizontal} fade={false}
            class_name={styles::scroller} data-flx="channel.channel-attachment-area.scroller">
            <ul className={styles::channelAttachmentArea} data-flx="channel.channel-attachment-area.channel-attachment-area">
                {items.collect::<Vec<_>>()}
            </ul>
        </Scroller>
        <div className={styles::divider} data-flx="channel.channel-attachment-area.divider" />
    </> }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(source: u64, target: u64, position: RelativePosition) -> Option<Vec<u64>> {
        let files: Vec<_> = (1..=4).map(|id| Rc::new(CloudAttachment { id, ..Default::default() })).collect();
        moved(&files, source, target, position).map(|files| files.iter().map(|file| file.id).collect())
    }

    #[test]
    fn a_dropped_file_stands_on_the_side_it_was_dropped_on() {
        assert_eq!(order(1, 3, RelativePosition::After), Some(vec![2, 3, 1, 4]));
        assert_eq!(order(4, 2, RelativePosition::Before), Some(vec![1, 4, 2, 3]));
        assert_eq!(order(4, 2, RelativePosition::After), Some(vec![1, 2, 4, 3]));
        assert_eq!(order(2, 2, RelativePosition::After), None);
    }

    /// The source takes one off only for "after"; a file dropped before a later one lands behind it.
    #[test]
    fn dropped_before_a_later_file_it_lands_as_in_the_source() {
        assert_eq!(order(1, 3, RelativePosition::Before), Some(vec![2, 3, 1, 4]));
    }
}
