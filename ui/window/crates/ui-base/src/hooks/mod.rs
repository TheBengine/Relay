// SPDX-License-Identifier: AGPL-3.0-or-later

//! Hooks that several areas share.

pub mod swipe_velocity;
mod use_anti_shift_floating;
mod use_debounced_async_resource;
mod use_input_focus;
mod use_list_navigation;
mod use_roving_focus_list;
mod use_scroll_anchor;
mod use_text_overflow;

pub use crate::dnd::use_drag_auto_scroll;
pub use use_anti_shift_floating::*;
pub use use_debounced_async_resource::*;
pub use use_input_focus::{use_cursor_at_end, use_search_input_autofocus};
pub use use_list_navigation::*;
pub use use_roving_focus_list::*;
pub use use_scroll_anchor::*;
pub use use_text_overflow::*;
