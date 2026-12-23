// SPDX-License-Identifier: AGPL-3.0-or-later
// ui-base: react-dnd's `useDrag` and `useDrop`. Nothing is dragged yet; the shape is that of the library.

use crate::layout::dnd::dnd_types::{DragItemType, GuildDragItem, GuildDropResult};
use view::prelude::*;

pub struct DragSpec {
    pub kind: DragItemType,
    pub item: GuildDragItem,
    pub can_drag: bool,
    pub end: Callback,
    /// `preview(getEmptyImage(), {captureDraggingState: true})`
    pub empty_preview: bool,
}
pub struct Drag {
    pub is_dragging: bool,
    pub drag_ref: Callback<Option<web::Element>>,
}
pub fn use_drag(spec: DragSpec) -> Drag {
    let DragSpec { kind, item, can_drag, end, empty_preview } = spec;
    let _ = (kind.as_str(), item, can_drag, end, empty_preview);
    let drag_ref = use_callback((), |element: Option<web::Element>| {
        if let Some(element) = element {
            let _ = element.set_attribute("draggable", "true");
        }
    });
    Drag { is_dragging: false, drag_ref }
}

/// What `hover` and `drop` ask the monitor.
#[derive(Clone, Copy)]
pub struct DropMonitor {
    pub client_offset: Option<(f64, f64)>,
    pub can_drop: bool,
}
pub struct DropSpec {
    pub accept: &'static [DragItemType],
    pub can_drop: Callback<GuildDragItem, bool>,
    pub hover: Callback<(GuildDragItem, DropMonitor)>,
    pub drop: Callback<(GuildDragItem, DropMonitor), Option<GuildDropResult>>,
}
pub struct Drop {
    /// `monitor.isOver({shallow: true})`
    pub is_over: bool,
    pub drop_ref: Callback<Option<web::Element>>,
}
pub fn use_drop(spec: DropSpec) -> Drop {
    let DropSpec { accept, can_drop, hover, drop } = spec;
    let _ = (accept, can_drop, hover, drop);
    Drop { is_over: false, drop_ref: use_callback((), |_: Option<web::Element>| ()) }
}
