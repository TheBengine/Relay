// SPDX-License-Identifier: AGPL-3.0-or-later
// From react-dnd 16: hooks/useDragLayer.ts

use super::collector::use_collector;
use super::use_drag_drop_manager;
use crate::dnd::dnd_core::DragDropMonitor;
use std::rc::Rc;
use view::prelude::*;

/// `useDragLayer(collect)`: for a component that watches every drag without
/// taking part. It renders again when what `collect` answers changes:
/// `let dragging = use_drag_layer(|monitor| monitor.is_dragging() && monitor.get_item_type() == Some("guild-item"));`
pub fn use_drag_layer<C: Clone + PartialEq + 'static>(collect: impl Fn(&DragDropMonitor) -> C + 'static) -> C {
    let manager = use_drag_drop_manager();
    let monitor = manager.get_monitor().clone();
    let (collected, update) = use_collector(Rc::new(with!((monitor) move || collect(&monitor))), None);
    use_effect(Always, with!((monitor, update) move || monitor.subscribe_to_offset_change(move || update())));
    use_effect(Always, move || monitor.subscribe_to_state_change(move || update(), None));
    collected
}
