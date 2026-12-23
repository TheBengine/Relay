// SPDX-License-Identifier: AGPL-3.0-or-later

//! Hooks and small rules that several areas share. `useMergeRefs` is not among
//! them: an element takes any number of `ref={}`, and `Attrs::refer` adds one.

pub mod drag_monitor;
mod shared;
pub mod text_entry_element_policy;
mod use_drag_auto_scroll;
mod use_hover_deferred_ordered_items;
mod use_roving_focus_list;

pub use shared::Shared;
pub use use_drag_auto_scroll::{use_drag_auto_scroll, DragAutoScroll, DragAutoScrollAxis};
pub use use_hover_deferred_ordered_items::{use_hover_deferred_ordered_items, HoverDeferredOrder};
pub use use_roving_focus_list::{use_roving_focus_list, RovingFocus};
