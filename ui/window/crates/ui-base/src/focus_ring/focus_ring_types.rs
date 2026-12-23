// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/focus_ring/FocusRingTypes.ts

use view::prelude::*;
use view::IntoProp;

pub const FOCUS_RING_COLOR_CSS_PROPERTY: &str = "--focus-ring-color";
pub const FOCUS_RING_RADIUS_CSS_PROPERTY: &str = "--focus-ring-radius";

/// How far the ring stands inside the element; negative is outside. A prop takes a number for all sides too.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Offset {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}
impl Offset {
    pub const fn all(by: f64) -> Self {
        Self { top: by, right: by, bottom: by, left: by }
    }
}
macro_rules! numbers {
    ($($ty:ty)*) => {$(
        impl From<$ty> for Offset { fn from(by: $ty) -> Self { Self::all(by.into()) } }
        impl IntoProp<Offset> for $ty { fn into_prop(self) -> Offset { self.into() } }
    )*};
}
numbers!(i32 f64);

#[derive(Clone, PartialEq, Default)]
pub struct ShowOpts {
    pub class_name: Option<Str>,
    pub offset: Offset,
    pub z_index: Option<i32>,
}
