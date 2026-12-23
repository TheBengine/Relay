// SPDX-License-Identifier: AGPL-3.0-or-later
// After @floating-ui/core: the steps between "beside it" and the final place

use super::compute::{ArrowData, HideData, OffsetData, Overflow, Reset, ShiftData, Placing, Step};
use super::elements::OffsetParent;
use super::geometry::{align_sides, clamp, opposite_axis_placements, Axis, Coords, Sides};
use super::platform::{dimensions, offset_parent};
use super::{Align, Placement, Side};
use std::any::TypeId;
use std::rc::Rc;
use view::prelude::*;

/// One step. They run in the order of the list; made with [`offset`], [`flip`], [`shift`], [`size`], [`arrow`],
/// [`custom`], or from their own structs (`Flip { main_axis: false, ..Flip::default() }.into()`).
/// Two are equal when they do the same, so a list may be made anew in every render.
#[derive(Clone, PartialEq)]
pub enum Middleware {
    Offset(Offset),
    Flip(Flip),
    Shift(Shift),
    Size(Size),
    Arrow(Arrow),
    Hide(Overflow),
    Custom(Custom),
}

macro_rules! from {
    ($($name:ident)*) => {$(
        impl From<$name> for Middleware {
            fn from(step: $name) -> Self { Middleware::$name(step) }
        }
    )*};
}
from!(Offset Flip Shift Size Arrow);

/// `offset(8)`.
pub fn offset(main_axis: impl Into<f64>) -> Middleware {
    Offset { main_axis: main_axis.into(), ..Offset::default() }.into()
}
/// `flip({padding, boundary})`: `flip(())`, `flip(16.0)`, `flip(Overflow::padding(8.0).within(&element))`.
pub fn flip(overflow: impl Into<Overflow>) -> Middleware {
    Flip { overflow: overflow.into(), ..Flip::default() }.into()
}
/// `shift({padding, boundary})`, as [`flip`].
pub fn shift(overflow: impl Into<Overflow>) -> Middleware {
    Shift { overflow: overflow.into(), ..Shift::default() }.into()
}
/// `size({apply, padding})`: `apply` writes the size on the element.
/// As in the source, a new closure from the same place in the code counts as the same one,
/// so what it captures must not change (read a `Ref` or `State` in it).
pub fn size<F: Fn(&Placing, Available) + 'static>(overflow: impl Into<Overflow>, apply: F) -> Middleware {
    Size { overflow: overflow.into(), apply: Rc::new(apply), id: TypeId::of::<F>() }.into()
}
/// `arrow({element})`; nothing happens while the ref is empty.
pub fn arrow(element: impl Into<ArrowElement>) -> Middleware {
    Arrow { element: element.into(), padding: Sides::default() }.into()
}
/// Any other step. Equality as for [`size`].
pub fn custom<F: Fn(&Placing) -> Step + 'static>(run: F) -> Middleware {
    Middleware::Custom(Custom { run: Rc::new(run), id: TypeId::of::<F>() })
}

impl Middleware {
    pub(crate) fn run(&self, state: &mut Placing) -> Step {
        match self {
            Middleware::Offset(step) => step.run(state),
            Middleware::Flip(step) => step.run(state),
            Middleware::Shift(step) => step.run(state),
            Middleware::Size(step) => step.run(state),
            Middleware::Arrow(step) => step.run(state),
            Middleware::Hide(overflow) => hide(overflow, state),
            Middleware::Custom(step) => (step.run)(state),
        }
    }
}

#[derive(Clone)]
pub struct Custom {
    run: Rc<dyn Fn(&Placing) -> Step>,
    id: TypeId,
}
impl PartialEq for Custom {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

// ---- offset ----

/// How far from the reference.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Offset {
    pub main_axis: f64,
    pub cross_axis: f64,
    /// Instead of `cross_axis` where the placement is aligned; counts inwards from that edge.
    pub alignment_axis: Option<f64>,
}

impl Offset {
    fn run(&self, state: &mut Placing) -> Step {
        let Placement { side, align } = state.placement;
        let vertical = side.axis() == Axis::Y;
        let main = self.main_axis * if matches!(side, Side::Left | Side::Top) { -1.0 } else { 1.0 };
        let cross = match (align, self.alignment_axis) {
            (Some(Align::End), Some(by)) => -by,
            (Some(Align::Start), Some(by)) => by,
            _ => self.cross_axis,
        };
        let by = if vertical {
            Coords { x: cross * if state.is_rtl() { -1.0 } else { 1.0 }, y: main }
        } else {
            Coords { x: main, y: cross }
        };
        let arrow_moved = state.data.arrow.is_some_and(|arrow| arrow.alignment_offset.is_some_and(|by| by != 0.0));
        if arrow_moved && state.data.offset.is_some_and(|known| known.placement == state.placement) {
            return Step::default();
        }
        state.data.offset = Some(OffsetData { x: by.x, y: by.y, placement: state.placement });
        Coords { x: state.x + by.x, y: state.y + by.y }.into()
    }
}

// ---- flip ----

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CrossAxis {
    #[default]
    Check,
    Ignore,
    /// `'alignment'`: only for turning the alignment around.
    Alignment,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FallbackStrategy {
    #[default]
    BestFit,
    InitialPlacement,
}

/// Another side when there is no room on this one.
#[derive(Clone, PartialEq)]
pub struct Flip {
    pub overflow: Overflow,
    pub main_axis: bool,
    pub cross_axis: CrossAxis,
    pub fallback_placements: Option<Vec<Placement>>,
    pub fallback_strategy: FallbackStrategy,
    pub fallback_axis_side: Option<Align>,
    pub flip_alignment: bool,
}
impl Default for Flip {
    fn default() -> Self {
        Self {
            overflow: Overflow::default(),
            main_axis: true,
            cross_axis: CrossAxis::Check,
            fallback_placements: None,
            fallback_strategy: FallbackStrategy::BestFit,
            fallback_axis_side: None,
            flip_alignment: true,
        }
    }
}

impl Flip {
    fn run(&self, state: &mut Placing) -> Step {
        if state.data.arrow.is_some_and(|arrow| arrow.alignment_offset.is_some_and(|by| by != 0.0)) {
            return Step::default();
        }
        let (placement, initial) = (state.placement, state.initial_placement);
        let rtl = state.is_rtl();
        let mut placements = vec![initial];
        match &self.fallback_placements {
            Some(given) => placements.extend(given),
            None => {
                if initial.align.is_none() || !self.flip_alignment {
                    placements.push(initial.opposite());
                } else {
                    placements.extend(initial.expanded());
                }
                if let Some(towards) = self.fallback_axis_side {
                    placements.extend(opposite_axis_placements(initial, self.flip_alignment, towards, rtl));
                }
            }
        }
        let overflow = state.overflow(&self.overflow);
        let mut overflows = Vec::with_capacity(3);
        if self.main_axis {
            overflows.push(overflow.at(placement.side));
        }
        if self.cross_axis != CrossAxis::Ignore {
            let sides = align_sides(placement, &state.rects.reference, &state.rects.floating, rtl);
            overflows.extend(sides.map(|side| overflow.at(side)));
        }
        let fits = overflows.iter().all(|by| *by <= 0.0);
        let mut tried = state.data.flip.overflows.clone();
        tried.push((placement, overflows));
        if fits {
            return Step::default();
        }
        let first = |overflows: &Vec<f64>| overflows.first().copied().unwrap_or(0.0);
        let next = state.data.flip.index + 1;
        if let Some(following) = placements.get(next).copied() {
            let leaves_axis = self.cross_axis == CrossAxis::Alignment && initial.side_axis() != following.side_axis();
            if !leaves_axis || tried.iter().all(|(at, by)| at.side_axis() != initial.side_axis() || first(by) > 0.0) {
                state.data.flip.index = next;
                state.data.flip.overflows = tried;
                return Reset::Placement(following).into();
            }
        }
        let least = |list: Vec<(Placement, f64)>| {
            // The first of equal ones, as JavaScript's stable sort has it.
            list.into_iter().reduce(|best, one| if one.1 < best.1 { one } else { best }).map(|(placement, _)| placement)
        };
        let fitting = tried.iter().filter(|(_, by)| first(by) <= 0.0).map(|(at, by)| (*at, by.get(1).copied().unwrap_or(0.0)));
        let chosen = least(fitting.collect()).or_else(|| match self.fallback_strategy {
            FallbackStrategy::InitialPlacement => Some(initial),
            FallbackStrategy::BestFit => {
                let allowed = tried.iter().filter(|(at, _)| {
                    self.fallback_axis_side.is_none() || at.side_axis() == initial.side_axis() || at.side_axis() == Axis::Y
                });
                least(allowed.map(|(at, by)| (*at, by.iter().filter(|by| **by > 0.0).sum())).collect())
            }
        });
        match chosen {
            Some(chosen) if chosen != placement => Reset::Placement(chosen).into(),
            _ => Step::default(),
        }
    }
}

// ---- shift ----

/// How far [`Shift`] may go: `limitShift`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Limit {
    pub offset: Offset,
    pub main_axis: bool,
    pub cross_axis: bool,
}
impl Default for Limit {
    fn default() -> Self {
        Self { offset: Offset::default(), main_axis: true, cross_axis: true }
    }
}

/// Moves along the edge of the reference until it is in view.
#[derive(Clone, PartialEq)]
pub struct Shift {
    pub overflow: Overflow,
    pub main_axis: bool,
    /// Also over the reference.
    pub cross_axis: bool,
    pub limit: Option<Limit>,
}
impl Default for Shift {
    fn default() -> Self {
        Self { overflow: Overflow::default(), main_axis: true, cross_axis: false, limit: None }
    }
}

impl Shift {
    fn run(&self, state: &mut Placing) -> Step {
        let overflow = state.overflow(&self.overflow);
        let cross = state.placement.side_axis();
        let main = cross.other();
        let mut coords = Coords { x: state.x, y: state.y };
        let kept_in = |axis: Axis, at: f64| {
            let (start, end) = if axis == Axis::Y { (overflow.top, overflow.bottom) } else { (overflow.left, overflow.right) };
            clamp(at + start, at, at - end)
        };
        if self.main_axis {
            coords.put(main, kept_in(main, coords.at(main)));
        }
        if self.cross_axis {
            coords.put(cross, kept_in(cross, coords.at(cross)));
        }
        if let Some(limit) = &self.limit {
            coords = limit.apply(state, coords);
        }
        state.data.shift = Some(ShiftData {
            x: coords.x - state.x,
            y: coords.y - state.y,
            enabled_x: if main == Axis::X { self.main_axis } else { self.cross_axis },
            enabled_y: if main == Axis::Y { self.main_axis } else { self.cross_axis },
        });
        coords.into()
    }
}

impl Limit {
    fn apply(&self, state: &Placing, mut coords: Coords) -> Coords {
        let cross = state.placement.side_axis();
        let main = cross.other();
        let (reference, floating) = (&state.rects.reference, &state.rects.floating);
        // Not `clamp`: only one of the two limits is looked at.
        let within = |at: f64, least: f64, most: f64| if at < least { least } else if at > most { most } else { at };
        if self.main_axis {
            let least = reference.at(main) - floating.length(main) + self.offset.main_axis;
            let most = reference.at(main) + reference.length(main) - self.offset.main_axis;
            coords.put(main, within(coords.at(main), least, most));
        }
        if self.cross_axis {
            let origin = matches!(state.placement.side, Side::Top | Side::Left);
            let moved = state.data.offset.map_or(0.0, |by| Coords { x: by.x, y: by.y }.at(cross));
            let (before, after) = if origin { (moved, -self.offset.cross_axis) } else { (self.offset.cross_axis, moved) };
            let least = reference.at(cross) - floating.length(cross) + before;
            let most = reference.at(cross) + reference.length(cross) + after;
            coords.put(cross, within(coords.at(cross), least, most));
        }
        coords
    }
}

// ---- size ----

/// The room there is for the floating thing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Available {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone)]
pub struct Size {
    overflow: Overflow,
    apply: Rc<dyn Fn(&Placing, Available)>,
    id: TypeId,
}
impl PartialEq for Size {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.overflow == other.overflow
    }
}

impl Size {
    fn run(&self, state: &mut Placing) -> Step {
        let overflow = state.overflow(&self.overflow);
        let Placement { side, align } = state.placement;
        let (width, height) = (state.rects.floating.width, state.rects.floating.height);
        let (height_side, width_side) = match side {
            Side::Top | Side::Bottom => {
                let to_left = align == Some(if state.is_rtl() { Align::Start } else { Align::End });
                (side, if to_left { Side::Left } else { Side::Right })
            }
            _ => (if align == Some(Align::End) { Side::Top } else { Side::Bottom }, side),
        };
        let most = Available { width: width - overflow.left - overflow.right, height: height - overflow.top - overflow.bottom };
        let mut room = Available {
            width: (width - overflow.at(width_side)).min(most.width),
            height: (height - overflow.at(height_side)).min(most.height),
        };
        match state.data.shift {
            Some(shift) => {
                if shift.enabled_x {
                    room.width = most.width;
                }
                if shift.enabled_y {
                    room.height = most.height;
                }
            }
            None if align.is_none() => {
                if side.axis() == Axis::Y {
                    room.width = width - 2.0 * overflow.left.max(overflow.right);
                } else {
                    room.height = height - 2.0 * overflow.top.max(overflow.bottom);
                }
            }
            None => {}
        }
        (self.apply)(state, room);
        if dimensions(state.floating) == (width, height) { Step::default() } else { Reset::Rects.into() }
    }
}

// ---- arrow ----

#[derive(Clone, PartialEq)]
pub enum ArrowElement {
    Ref(Ref<Option<HtmlElement>>),
    Element(HtmlElement),
}
impl From<Ref<Option<HtmlElement>>> for ArrowElement {
    fn from(element: Ref<Option<HtmlElement>>) -> Self {
        ArrowElement::Ref(element)
    }
}
impl From<HtmlElement> for ArrowElement {
    fn from(element: HtmlElement) -> Self {
        ArrowElement::Element(element)
    }
}

/// Points an arrow at the middle of the reference.
#[derive(Clone, PartialEq)]
pub struct Arrow {
    pub element: ArrowElement,
    pub padding: Sides,
}

impl Arrow {
    fn run(&self, state: &mut Placing) -> Step {
        let Some(element) = (match &self.element {
            ArrowElement::Ref(element) => element.get(),
            ArrowElement::Element(element) => Some(element.clone()),
        }) else {
            return Step::default();
        };
        let axis = state.placement.align_axis();
        let (width, height) = dimensions(&element);
        let length = if axis == Axis::Y { height } else { width };
        let (reference, floating) = (&state.rects.reference, &state.rects.floating);
        let at = Coords { x: state.x, y: state.y }.at(axis);
        let end = reference.length(axis) + reference.at(axis) - at - floating.length(axis);
        let start = at - reference.at(axis);
        let inside = |element: &web::Element| {
            f64::from(if axis == Axis::Y { element.client_height() } else { element.client_width() })
        };
        let own = match offset_parent(&element) {
            OffsetParent::Element(parent) => inside(&parent),
            OffsetParent::Window(_) => 0.0,
        };
        let size = [own, inside(state.floating)].into_iter().find(|size| *size != 0.0).unwrap_or(floating.length(axis));
        let to_reference = end / 2.0 - start / 2.0;
        // A padding so large that the arrow could not stand in the middle is made smaller.
        let largest = size / 2.0 - length / 2.0 - 1.0;
        let (first, last) = if axis == Axis::Y { (self.padding.top, self.padding.bottom) } else { (self.padding.left, self.padding.right) };
        let (first, last) = (first.min(largest), last.min(largest));
        let most = size - length - last;
        let center = size / 2.0 - length / 2.0 + to_reference;
        let offset = clamp(first, center, most);
        // Beside a small reference the arrow would point past it: move the whole thing once.
        let moves = state.data.arrow.is_none()
            && state.placement.align.is_some()
            && center != offset
            && reference.length(axis) / 2.0 - (if center < first { first } else { last }) - length / 2.0 < 0.0;
        let by = match moves {
            true if center < first => center - first,
            true => center - most,
            false => 0.0,
        };
        let known = state.data.arrow.unwrap_or_default();
        state.data.arrow = Some(ArrowData {
            x: if axis == Axis::X { Some(offset) } else { known.x },
            y: if axis == Axis::Y { Some(offset) } else { known.y },
            center_offset: center - offset - by,
            alignment_offset: if moves { Some(by) } else { known.alignment_offset },
        });
        let mut step = Step { reset: moves.then_some(Reset::Again), ..Step::default() };
        *(if axis == Axis::X { &mut step.x } else { &mut step.y }) = Some(at + by);
        step
    }
}

// ---- hide ----

/// Tells whether the reference, or the floating thing, has left the part that can be seen.
fn hide(overflow: &Overflow, state: &mut Placing) -> Step {
    let is_gone = |by: Sides, rect: &super::Rect| {
        by.top >= rect.height || by.right >= rect.width || by.bottom >= rect.height || by.left >= rect.width
    };
    let reference_hidden = is_gone(state.overflow_of(overflow, true), &state.rects.reference);
    let escaped = Overflow { alt_boundary: true, ..overflow.clone() };
    let escaped = is_gone(state.overflow(&escaped), &state.rects.floating);
    state.data.hide = HideData { reference_hidden, escaped };
    Step::default()
}
