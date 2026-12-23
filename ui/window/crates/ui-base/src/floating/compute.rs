// SPDX-License-Identifier: AGPL-3.0-or-later
// After @floating-ui/core

use super::elements::{OffsetParent, Reference};
use super::geometry::{Axis, Coords, Rect, Sides};
use super::middleware::Middleware;
use super::platform::{self, Boundary, ClippingCache, RootBoundary};
use super::{Align, Placement, Side};
use view::web::Element;

/// `position:` of the floating thing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Strategy {
    #[default]
    Absolute,
    Fixed,
}
impl Strategy {
    pub fn as_str(self) -> &'static str {
        match self {
            Strategy::Absolute => "absolute",
            Strategy::Fixed => "fixed",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rects {
    /// Inside the offset parent.
    pub reference: Rect,
    /// Only the size counts.
    pub floating: Rect,
}

/// What the steps found out: `middlewareData`.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Data {
    pub offset: Option<OffsetData>,
    pub arrow: Option<ArrowData>,
    pub shift: Option<ShiftData>,
    pub(crate) flip: FlipData,
    pub hide: HideData,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct OffsetData {
    pub x: f64,
    pub y: f64,
    pub placement: Placement,
}
/// Where the arrow stands inside the floating thing: `x` above and below, `y` beside the reference.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct ArrowData {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub center_offset: f64,
    pub alignment_offset: Option<f64>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ShiftData {
    pub x: f64,
    pub y: f64,
    pub(crate) enabled_x: bool,
    pub(crate) enabled_y: bool,
}
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct FlipData {
    pub index: usize,
    pub overflows: Vec<(Placement, Vec<f64>)>,
}
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct HideData {
    pub reference_hidden: bool,
    pub escaped: bool,
}

/// What a step sees.
pub struct Placing<'a> {
    pub x: f64,
    pub y: f64,
    pub initial_placement: Placement,
    pub placement: Placement,
    pub strategy: Strategy,
    pub rects: Rects,
    pub data: Data,
    pub reference: &'a Reference,
    pub floating: &'a Element,
    pub(crate) cache: ClippingCache,
}

/// What a step answers: new coordinates, or to begin again with something else.
#[derive(Clone, Copy, Default)]
pub struct Step {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub reset: Option<Reset>,
}
#[derive(Clone, Copy)]
pub enum Reset {
    /// Again with the arrow taken into account.
    Again,
    Placement(Placement),
    /// The size changed: measure again.
    Rects,
}
impl From<Coords> for Step {
    fn from(coords: Coords) -> Self {
        Self { x: Some(coords.x), y: Some(coords.y), reset: None }
    }
}
impl From<Reset> for Step {
    fn from(reset: Reset) -> Self {
        Self { reset: Some(reset), ..Self::default() }
    }
}

fn coords_of(rects: &Rects, placement: Placement, rtl: bool) -> Coords {
    let Rects { reference, floating } = rects;
    let x = reference.x + reference.width / 2.0 - floating.width / 2.0;
    let y = reference.y + reference.height / 2.0 - floating.height / 2.0;
    let mut coords = match placement.side {
        Side::Top => Coords { x, y: reference.y - floating.height },
        Side::Bottom => Coords { x, y: reference.y + reference.height },
        Side::Right => Coords { x: reference.x + reference.width, y },
        Side::Left => Coords { x: reference.x - floating.width, y },
    };
    if let Some(align) = placement.align {
        let axis = placement.align_axis();
        let by = reference.length(axis) / 2.0 - floating.length(axis) / 2.0;
        let to = if align == Align::End { 1.0 } else { -1.0 } * if rtl && axis == Axis::X { -1.0 } else { 1.0 };
        coords.put(axis, coords.at(axis) + by * to);
    }
    coords
}

/// What a step looks at to see whether something sticks out.
#[derive(Clone, PartialEq, Default)]
pub struct Overflow {
    /// Kept free at the edges.
    pub padding: Sides,
    pub boundary: Boundary,
    pub root: RootBoundary,
    /// What clips the reference counts, not what clips the floating thing.
    pub alt_boundary: bool,
}
impl Overflow {
    pub fn padding(padding: impl Into<Sides>) -> Self {
        Self { padding: padding.into(), ..Self::default() }
    }
    pub fn within(mut self, boundary: impl Into<Boundary>) -> Self {
        self.boundary = boundary.into();
        self
    }
}
impl From<f64> for Overflow {
    fn from(padding: f64) -> Self {
        Self::padding(padding)
    }
}
impl From<()> for Overflow {
    fn from((): ()) -> Self {
        Self::default()
    }
}

impl Placing<'_> {
    /// How far it sticks out on each side; less than 0 is room that is left.
    pub fn overflow(&self, how: &Overflow) -> Sides {
        self.overflow_of(how, false)
    }

    pub(crate) fn overflow_of(&self, how: &Overflow, of_reference: bool) -> Sides {
        let seen_from = if how.alt_boundary != of_reference { self.reference.element() } else { Some(self.floating) };
        let root = seen_from.is_none().then(|| super::elements::document_of(self.floating).document_element()).flatten();
        let clip = match seen_from.or(root.as_ref()) {
            Some(element) => platform::clipping_rect(element, &how.boundary, how.root, self.strategy, &self.cache),
            None => Rect::default(),
        };
        let rect = if of_reference { self.rects.reference } else { Rect { x: self.x, y: self.y, ..self.rects.floating } };
        let parent = platform::offset_parent(self.floating);
        let scale = match &parent {
            OffsetParent::Element(parent) => platform::scale_of(parent),
            OffsetParent::Window(_) => Coords::ONE,
        };
        let rect = platform::to_viewport(self.floating, rect, &parent, self.strategy);
        Sides {
            top: (clip.top() - rect.top() + how.padding.top) / scale.y,
            bottom: (rect.bottom() - clip.bottom() + how.padding.bottom) / scale.y,
            left: (clip.left() - rect.left() + how.padding.left) / scale.x,
            right: (rect.right() - clip.right() + how.padding.right) / scale.x,
        }
    }

    pub fn is_rtl(&self) -> bool {
        platform::is_rtl(self.floating)
    }
}

/// Where the floating thing goes.
#[derive(Clone, PartialEq, Debug)]
pub struct Position {
    pub x: f64,
    pub y: f64,
    pub placement: Placement,
    pub data: Data,
}

/// As often as steps may begin again before it is given up.
const MAX_RESETS: u32 = 50;

/// `computePosition(reference, floating, {placement, strategy, middleware})`, at once instead of in a promise.
/// The floating element must be on the page already.
pub fn compute_position(
    reference: &Reference,
    floating: &Element,
    placement: Placement,
    strategy: Strategy,
    middleware: &[Middleware],
) -> Position {
    let rtl = platform::is_rtl(floating);
    let rects = platform::element_rects(reference, floating, strategy);
    let Coords { x, y } = coords_of(&rects, placement, rtl);
    let mut state = Placing {
        x,
        y,
        initial_placement: placement,
        placement,
        strategy,
        rects,
        data: Data::default(),
        reference,
        floating,
        cache: ClippingCache::default(),
    };
    let (mut at, mut resets) = (0, 0);
    while let Some(step) = middleware.get(at) {
        at += 1;
        let answer = step.run(&mut state);
        state.x = answer.x.unwrap_or(state.x);
        state.y = answer.y.unwrap_or(state.y);
        let Some(reset) = answer.reset else { continue };
        if resets == MAX_RESETS {
            continue;
        }
        resets += 1;
        at = 0;
        match reset {
            Reset::Again => continue,
            Reset::Placement(placement) => state.placement = placement,
            Reset::Rects => state.rects = platform::element_rects(reference, floating, strategy),
        }
        let coords = coords_of(&state.rects, state.placement, rtl);
        (state.x, state.y) = (coords.x, coords.y);
    }
    Position { x: state.x, y: state.y, placement: state.placement, data: state.data }
}
