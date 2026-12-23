// SPDX-License-Identifier: AGPL-3.0-or-later

//! Panes the user makes larger or smaller at their edges.

pub mod floating_pane_math;
mod floating_pane_resize_handles;
mod resizable_pane_handles;
mod resizable_pane_size;
mod side_panel_resize_handle;
mod sidebar_resize_handle;
mod use_resizable_pane;

pub use floating_pane_math::*;
pub use floating_pane_resize_handles::FloatingPaneResizeHandles;
pub use resizable_pane_handles::ResizablePaneHandles;
pub use resizable_pane_size::{PaneSize, ResizablePaneWidthSnap};
pub use side_panel_resize_handle::SidePanelResizeHandle;
pub use sidebar_resize_handle::SidebarResizeHandle;
pub use use_resizable_pane::{
    use_resizable_pane, ResizablePane, UseResizablePaneOptions, RESIZABLE_PANE_DEFAULT_VIEWPORT_PADDING,
};
