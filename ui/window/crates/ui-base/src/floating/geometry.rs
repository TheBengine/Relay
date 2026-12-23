// SPDX-License-Identifier: AGPL-3.0-or-later
// After @floating-ui/utils

use super::{Align, Placement, Side};
use view::web;

/// Where something is: from the left and top of the window, or of what it is placed in.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }
    pub fn left(&self) -> f64 {
        self.x
    }
    pub fn top(&self) -> f64 {
        self.y
    }
    pub fn right(&self) -> f64 {
        self.x + self.width
    }
    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }
    pub(crate) fn at(&self, axis: Axis) -> f64 {
        if axis == Axis::X { self.x } else { self.y }
    }
    pub(crate) fn length(&self, axis: Axis) -> f64 {
        if axis == Axis::X { self.width } else { self.height }
    }
}
impl From<web::DomRect> for Rect {
    fn from(rect: web::DomRect) -> Self {
        Self::new(rect.x(), rect.y(), rect.width(), rect.height())
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Coords {
    pub x: f64,
    pub y: f64,
}
impl Coords {
    pub const ZERO: Coords = Coords { x: 0.0, y: 0.0 };
    pub const ONE: Coords = Coords { x: 1.0, y: 1.0 };
    pub(crate) fn at(&self, axis: Axis) -> f64 {
        if axis == Axis::X { self.x } else { self.y }
    }
    pub(crate) fn put(&mut self, axis: Axis, value: f64) {
        if axis == Axis::X { self.x = value } else { self.y = value }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Axis {
    X,
    Y,
}
impl Axis {
    pub(crate) fn other(self) -> Self {
        if self == Axis::X { Axis::Y } else { Axis::X }
    }
}

/// One number for each side: a padding, or how much sticks out there.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Sides {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}
impl Sides {
    pub const fn all(value: f64) -> Self {
        Self { top: value, right: value, bottom: value, left: value }
    }
    pub fn at(&self, side: Side) -> f64 {
        match side {
            Side::Top => self.top,
            Side::Right => self.right,
            Side::Bottom => self.bottom,
            Side::Left => self.left,
        }
    }
}
impl From<f64> for Sides {
    fn from(value: f64) -> Self {
        Self::all(value)
    }
}

impl Side {
    pub(crate) fn opposite(self) -> Side {
        match self {
            Side::Top => Side::Bottom,
            Side::Right => Side::Left,
            Side::Bottom => Side::Top,
            Side::Left => Side::Right,
        }
    }
    /// The axis on which it stands away from the reference.
    pub fn axis(self) -> Axis {
        if matches!(self, Side::Top | Side::Bottom) { Axis::Y } else { Axis::X }
    }
}

impl Placement {
    pub(crate) fn side_axis(self) -> Axis {
        self.side.axis()
    }
    pub(crate) fn align_axis(self) -> Axis {
        self.side.axis().other()
    }
    pub(crate) fn opposite(self) -> Placement {
        Placement { side: self.side.opposite(), ..self }
    }
    pub(crate) fn opposite_align(self) -> Placement {
        let align = self.align.map(|align| if align == Align::Start { Align::End } else { Align::Start });
        Placement { align, ..self }
    }
    pub(crate) fn expanded(self) -> [Placement; 3] {
        [self.opposite_align(), self.opposite(), self.opposite().opposite_align()]
    }
}

/// The two sides an aligned thing may stick out at, the likelier first.
pub(crate) fn align_sides(placement: Placement, reference: &Rect, floating: &Rect, rtl: bool) -> [Side; 2] {
    let axis = placement.align_axis();
    let main = if axis == Axis::X {
        if placement.align == Some(if rtl { Align::End } else { Align::Start }) { Side::Right } else { Side::Left }
    } else if placement.align == Some(Align::Start) {
        Side::Bottom
    } else {
        Side::Top
    };
    let main = if reference.length(axis) > floating.length(axis) { main.opposite() } else { main };
    [main, main.opposite()]
}

pub(crate) fn opposite_axis_placements(placement: Placement, flip_align: bool, towards: Align, rtl: bool) -> Vec<Placement> {
    let start = towards == Align::Start;
    let sides = match placement.side {
        Side::Top | Side::Bottom if start != rtl => [Side::Left, Side::Right],
        Side::Top | Side::Bottom => [Side::Right, Side::Left],
        _ if start => [Side::Top, Side::Bottom],
        _ => [Side::Bottom, Side::Top],
    };
    let mut list = sides.map(|side| Placement { side, align: placement.align }).to_vec();
    if placement.align.is_some() && flip_align {
        list.extend(list.clone().into_iter().map(Placement::opposite_align));
    }
    list
}

/// `Math.round`.
pub(crate) fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// JavaScript's order: `start` wins when the limits cross.
pub(crate) fn clamp(start: f64, value: f64, end: f64) -> f64 {
    start.max(value.min(end))
}
