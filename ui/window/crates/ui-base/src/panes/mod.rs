// SPDX-License-Identifier: AGPL-3.0-or-later

//! Panes the user makes larger or smaller at their edges.

pub mod floating_pane_math;
mod floating_pane_resize_handles;
mod resizable_pane_handles;
mod resizable_pane_size;
mod use_resizable_pane;

pub use floating_pane_math::*;
pub use floating_pane_resize_handles::FloatingPaneResizeHandles;
pub use resizable_pane_handles::ResizablePaneHandles;
pub use resizable_pane_size::{PaneSize, ResizablePaneWidthSnap};
pub use use_resizable_pane::{
    use_resizable_pane, ResizablePane, UseResizablePaneOptions, RESIZABLE_PANE_DEFAULT_VIEWPORT_PADDING,
};
