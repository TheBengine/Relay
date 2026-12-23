// SPDX-License-Identifier: AGPL-3.0-or-later

//! Hooks that several areas share.

pub mod swipe_velocity;
mod use_anti_shift_floating;
mod use_context_menu_trigger;
mod use_debounced_async_resource;
mod use_document;
mod use_hover;
mod use_hover_deferred_ordered_items;
mod use_input_focus;
mod use_layout_held_until_input;
mod use_list_navigation;
mod use_prefers_reduced_motion;
pub mod use_pressable;
mod use_roving_focus_list;
mod use_scroll_anchor;
mod use_should_animate;
mod use_text_overflow;

pub use crate::dnd::use_drag_auto_scroll;
pub use use_anti_shift_floating::*;
pub use use_context_menu_trigger::*;
pub use use_debounced_async_resource::*;
pub use use_document::*;
pub use use_hover::use_hover;
pub use use_hover_deferred_ordered_items::use_hover_deferred_ordered_items;
pub use use_input_focus::{use_cursor_at_end, use_search_input_autofocus};
pub use use_layout_held_until_input::*;
pub use use_list_navigation::*;
pub use use_prefers_reduced_motion::use_prefers_reduced_motion;
pub use use_roving_focus_list::*;
pub use use_scroll_anchor::*;
pub use use_should_animate::*;
pub use use_text_overflow::*;
