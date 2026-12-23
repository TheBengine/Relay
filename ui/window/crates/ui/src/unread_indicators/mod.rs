// SPDX-License-Identifier: AGPL-3.0-or-later

//! The floating "New" at the upper and lower edge of a list with unread things
//! out of sight: in the community rail, the channel list and the direct messages.

pub mod floating_unread_edges;
mod floating_unread_indicators;
mod floating_unread_target_registry;
mod scroll_indicator_overlay;
pub mod scroll_indicator_state_machine;
pub mod unread_channel_order;

pub use floating_unread_edges::{FloatingUnreadTarget, FloatingUnreadTargetBounds, VerticalEdge};
pub use floating_unread_indicators::FloatingUnreadIndicators;
pub use floating_unread_target_registry::{use_floating_unread_target_registry, FloatingUnreadTargetRegistry};
pub use scroll_indicator_overlay::ScrollIndicatorOverlay;
pub use scroll_indicator_state_machine::ScrollIndicatorSeverity;
