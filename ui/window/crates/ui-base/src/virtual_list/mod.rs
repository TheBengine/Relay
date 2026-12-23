// SPDX-License-Identifier: AGPL-3.0-or-later

//! Long lists of which only the visible part is made: `@tanstack/virtual`,
//! and the rows of known height that the pickers and the member list share.

pub mod picker_row_layout;
pub mod tanstack_virtual_core;
pub mod use_virtualizer;

pub use picker_row_layout::{find_row_for_offset, get_row_window, RowWindow};
pub use tanstack_virtual_core::{VirtualItem, VirtualizerOptions};
pub use use_virtualizer::{use_virtualizer, Virtualizer};
