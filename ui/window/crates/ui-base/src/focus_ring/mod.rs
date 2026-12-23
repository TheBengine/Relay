// SPDX-License-Identifier: AGPL-3.0-or-later

//! The ring around what has the keyboard.
//!
//! ```ignore
//! <FocusRing offset={-2}><button type="button" onClick={...}>"Save"</button></FocusRing>
//! <FocusRing offset={Offset { top: 2.0, bottom: 2.0, ..Offset::all(4.0) }} ringTarget={row}>...</FocusRing>
//! ```
//! The ring is drawn by the nearest `FocusRingScope`, which stands once in
//! every container that scrolls or floats by itself.

mod focus_ring_context;
mod focus_ring_scope;
mod focus_ring_types;
#[allow(clippy::module_inception)]
mod focus_ring;

pub use focus_ring::FocusRing;
pub use focus_ring_context::{FocusRingContextManager, FOCUS_RING_CONTEXT};
pub use focus_ring_scope::{rings_enabled, set_rings_enabled, FocusRingScope};
pub use focus_ring_types::{Offset, ShowOpts};
