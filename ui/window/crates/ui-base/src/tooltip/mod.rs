// SPDX-License-Identifier: AGPL-3.0-or-later

//! The small text beside what the pointer or the keyboard is on.
//!
//! ```ignore
//! <Tooltip text="Mute" position={TooltipPosition::Top}>
//!     <button onClick={mute}>...</button>
//! </Tooltip>
//! <Tooltip text={|| jsx! { <TooltipWithKeybind label="Mute" /> }}>...</Tooltip>
//! ```
//! The child gets handlers, a `ref` and `aria-describedby`; a component needs a
//! `#[rest]` parameter for that, else a `<span>` is put around it.
//! [`use_hover_floating_tooltip`] is for those the pointer may go into.

mod hover_floating_tooltip;
#[allow(clippy::module_inception)]
mod tooltip;
mod tooltip_container;
mod tooltip_exclusivity;
mod tooltip_handoff;
mod tooltip_scroll_coordinator;
mod tooltip_state_machine;

pub use hover_floating_tooltip::{
    use_hover_floating_tooltip, HoverFloatingTooltip, HoverFloatingTooltipSurface, HoverFloatingTooltipTrigger,
};
pub use tooltip::{fullscreen_overflow_boundary, use_tooltip_portal_root, Tooltip};
pub use tooltip_container::{TooltipKind, TooltipMaxWidth, TooltipSize};
pub use tooltip_exclusivity::use_exclusive_tooltip;
pub use tooltip_handoff::{is_tooltip_handoff_warm, mark_tooltip_open};
pub use tooltip_scroll_coordinator::{on_tooltip_scroll_hide, tooltip_scroll_suppress_remaining_ms};

/// On which side of its child a tooltip stands.
pub use crate::floating::Side as TooltipPosition;
