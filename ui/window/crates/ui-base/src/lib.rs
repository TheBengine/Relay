// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the other controls stand on: motion, scrolling, placing things beside
//! others, tooltips, popouts, focus, and the settings they obey (reduced
//! motion, keyboard use, theme). Use it through `ui`.
//!
//! Folders are those of the source: `features/ui/x` is `x`, the shared part of
//! `features/app/hooks` and `features/ui/hooks` is `hooks`.

pub mod accessibility;
pub mod dnd;
pub mod floating;
pub mod focus_ring;
pub mod hooks;
pub mod motion;
pub mod overlay;
pub mod panes;
pub mod popout_window;
pub mod popover;
pub mod scroll_manager;
pub mod scroller;
pub mod state;
pub mod theme;
pub mod tooltip;
pub mod utils;
pub mod virtual_list;
