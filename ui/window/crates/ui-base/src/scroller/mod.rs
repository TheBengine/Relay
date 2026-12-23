// SPDX-License-Identifier: AGPL-3.0-or-later

//! `Scroller`, the window's own scrollbar, and the message column's `ScrollManager`.

#[allow(clippy::module_inception)]
pub mod scroller;
pub mod scroller_handle;
pub mod scroller_math;
pub mod scroller_track;
pub mod use_scroller_thumb;

pub use scroller::Scroller;
pub use scroller_handle::{use_scroller, Alignment, Glide, Reveal, ScrollerHandle, ScrollerState};
pub use scroller_math::ScrollAxis;

/// `overflow` of the box along its axis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ScrollOverflow {
    /// The track always shows.
    Scroll,
    #[default]
    Auto,
    Hidden,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Scrollbar {
    #[default]
    Thin,
    Regular,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ScrollbarTrackMode {
    /// Lies over the content.
    #[default]
    Overlay,
    /// Has its own strip beside the content.
    Reserve,
}

/// Which of the two boxes a `Scroller` tells its `onResize` about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Resized {
    Container,
    Content,
}
