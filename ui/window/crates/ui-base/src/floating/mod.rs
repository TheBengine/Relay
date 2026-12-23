// SPDX-License-Identifier: AGPL-3.0-or-later

//! Placing one thing beside another: what floating-ui does.
//!
//! ```ignore
//! let floating = use_floating(FloatingOptions {
//!     open: open.get(),
//!     placement: Placement::BOTTOM_START,
//!     middleware: vec![offset(8), flip(()), shift(8.0)],
//!     while_mounted: Some(AutoUpdate::default()),
//!     ..FloatingOptions::default()
//! });
//! jsx! {
//!     <button ref={&floating.set_reference}>"Open"</button>
//!     {open.get().then(|| jsx! { <div ref={&floating.set_floating} style={floating.styles()}>...</div> })}
//! }
//! ```
//! [`compute_position`] does the same once, without a component.

mod auto_update;
mod compute;
pub(crate) mod elements;
mod focus_manager;
mod geometry;
mod hover;
mod interactions;
mod mark_others;
mod middleware;
mod overlay;
mod placement;
mod platform;
mod portal;
mod tabbable;
mod use_floating;

pub use auto_update::{auto_update, AutoUpdate, Updating};
pub use compute::*;
pub use elements::{Reference, VirtualElement};
pub use focus_manager::{FloatingFocusManager, InitialFocus, ReturnFocus};
pub use geometry::{Axis, Coords, Rect, Sides};
pub use hover::{use_focus, use_hover, Hover};
pub use interactions::{
    use_click, use_dismiss, use_interactions, use_role, Dismiss, Interaction, Interactions, OpenChange, Reason,
};
pub use middleware::*;
pub use overlay::FloatingOverlay;
pub use placement::{Align, Placement, Side};
pub use platform::{dimensions, Boundary, RootBoundary};
pub use portal::FloatingPortal;
pub use use_floating::{use_floating, Elements, Floating, FloatingOptions, Refs};
