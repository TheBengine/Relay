// SPDX-License-Identifier: AGPL-3.0-or-later
// After @floating-ui/core and @base-ui/react/internals/useAnchorPositioning
//
// Where a menu goes, worked out from rectangles alone. The steps have the
// names and the meaning of floating-ui's middleware. To be replaced by
// `ui_base::floating` when that has them.

use ui_base::floating::{Align, Placement, Side};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn of(element: &view::web::Element) -> Self {
        let rect = element.get_bounding_client_rect();
        Self { x: rect.x(), y: rect.y(), width: rect.width(), height: rect.height() }
    }
    pub fn right(&self) -> f64 {
        self.x + self.width
    }
    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }
}

/// A length for each side: room to keep free, or how far something sticks out (negative: room left).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Sides {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

impl Sides {
    pub fn all(length: f64) -> Self {
        Self { top: length, right: length, bottom: length, left: length }
    }
    fn on(&self, side: Side) -> f64 {
        match side {
            Side::Top => self.top,
            Side::Right => self.right,
            Side::Bottom => self.bottom,
            Side::Left => self.left,
        }
    }
}

pub fn opposite(side: Side) -> Side {
    match side {
        Side::Top => Side::Bottom,
        Side::Bottom => Side::Top,
        Side::Left => Side::Right,
        Side::Right => Side::Left,
    }
}

/// Above or below, rather than beside.
pub fn is_vertical(side: Side) -> bool {
    matches!(side, Side::Top | Side::Bottom)
}

/// How a menu may give way.
#[derive(Clone, Copy, PartialEq)]
pub enum Avoid {
    /// A root menu stays on its side: it changes its alignment, then moves until it fits.
    Shift,
    /// A submenu changes sides, then moves along its trigger as long as both still touch.
    Flip,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Wish {
    pub placement: Placement,
    pub offset: f64,
    /// Kept free along the edges of the window.
    pub padding: Sides,
    pub avoid: Avoid,
    pub rtl: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placed {
    pub x: f64,
    pub y: f64,
    pub placement: Placement,
    pub available_width: f64,
    pub available_height: f64,
    /// For `transform-origin`: which end of the menu it grows from.
    pub origin: (Origin, Origin),
    /// The anchor cannot be seen.
    pub anchor_hidden: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Origin {
    Start,
    End,
    /// Pixels from the start.
    At(f64),
    /// Pixels beyond the end.
    Beyond(f64),
}

impl Origin {
    pub fn css(self) -> String {
        match self {
            Origin::Start => "0%".into(),
            Origin::End => "100%".into(),
            Origin::At(length) => format!("{length}px"),
            Origin::Beyond(length) => format!("calc(100% + {length}px)"),
        }
    }
}

/// `computeCoordsFromPlacement` with `offset`: beside the anchor, before anything gives way.
fn beside(anchor: Rect, size: (f64, f64), placement: Placement, offset: f64, rtl: bool) -> (f64, f64) {
    let (width, height) = size;
    let mut x = anchor.x + anchor.width / 2.0 - width / 2.0;
    let mut y = anchor.y + anchor.height / 2.0 - height / 2.0;
    match placement.side {
        Side::Top => y = anchor.y - height - offset,
        Side::Bottom => y = anchor.bottom() + offset,
        Side::Left => x = anchor.x - width - offset,
        Side::Right => x = anchor.right() + offset,
    }
    let direction = match placement.align {
        Some(Align::Start) => -1.0,
        Some(Align::End) => 1.0,
        None => 0.0,
    };
    if is_vertical(placement.side) {
        x += direction * (anchor.width / 2.0 - width / 2.0) * if rtl { -1.0 } else { 1.0 };
    } else {
        y += direction * (anchor.height / 2.0 - height / 2.0);
    }
    (x, y)
}

/// `detectOverflow`: how far `at` sticks out of `bounds` with `padding` kept free.
fn overflow(at: (f64, f64), size: (f64, f64), bounds: Rect, padding: Sides) -> Sides {
    Sides {
        top: bounds.y - at.1 + padding.top,
        bottom: at.1 + size.1 - bounds.bottom() + padding.bottom,
        left: bounds.x - at.0 + padding.left,
        right: at.0 + size.0 - bounds.right() + padding.right,
    }
}

fn clamp(value: f64, low: f64, high: f64) -> f64 {
    low.max(value.min(high))
}

/// `getAlignmentSides`: the ends at which an aligned menu can stick out, the likelier one first.
fn alignment_sides(placement: Placement, anchor: Rect, size: (f64, f64), rtl: bool) -> [Side; 2] {
    let start = placement.align == Some(Align::Start);
    let (first, longer) = if is_vertical(placement.side) {
        let to_right = placement.align == Some(if rtl { Align::End } else { Align::Start });
        (if to_right { Side::Right } else { Side::Left }, anchor.width > size.0)
    } else {
        (if start { Side::Bottom } else { Side::Top }, anchor.height > size.1)
    };
    let first = if longer { opposite(first) } else { first };
    [first, opposite(first)]
}

fn turned(placement: Placement) -> Placement {
    let align = placement.align.map(|align| match align {
        Align::Start => Align::End,
        Align::End => Align::Start,
    });
    Placement { align, ..placement }
}

/// `flip`: the first placement that fits, else the one that sticks out least.
fn flip(wish: &Wish, anchor: Rect, size: (f64, f64), window: Rect) -> Placement {
    let first = wish.placement;
    let other = Placement { side: opposite(first.side), ..first };
    let mut tries = vec![first, turned(first), other, turned(other)];
    let main = wish.avoid == Avoid::Flip;
    if main {
        // `fallbackAxisSideDirection: 'end'`.
        let sides = match (is_vertical(first.side), wish.rtl) {
            (true, false) => [Side::Right, Side::Left],
            (true, true) => [Side::Left, Side::Right],
            (false, _) => [Side::Bottom, Side::Top],
        };
        let around = sides.map(|side| Placement { side, ..first });
        tries.extend(around);
        tries.extend(around.map(turned));
    }
    // One pixel more than is kept free in the end, and another on the far side, so that the wish wins a tie.
    let mut padding = wish.padding;
    padding.top += if first.side == Side::Bottom { 2.0 } else { 1.0 };
    padding.bottom += if first.side == Side::Top { 2.0 } else { 1.0 };
    padding.left += if first.side == Side::Right { 2.0 } else { 1.0 };
    padding.right += if first.side == Side::Left { 2.0 } else { 1.0 };

    let same_axis = |placement: Placement| is_vertical(placement.side) == is_vertical(first.side);
    let mut seen: Vec<(Placement, Vec<f64>)> = Vec::new();
    for placement in tries {
        // The other axis comes into question only when nothing fits on this one.
        if !same_axis(placement) && !seen.iter().all(|(known, over)| !same_axis(*known) || over.first().is_some_and(|main| *main > 0.0)) {
            break;
        }
        let at = beside(anchor, size, placement, wish.offset, wish.rtl);
        let out = overflow(at, size, window, padding);
        let [near, far] = alignment_sides(placement, anchor, size, wish.rtl);
        let mut over = vec![out.on(near), out.on(far)];
        if main {
            over.insert(0, out.on(placement.side));
        }
        if over.iter().all(|length| *length <= 0.0) {
            return placement;
        }
        seen.push((placement, over));
    }
    let least = |measure: &dyn Fn(&[f64]) -> f64, fits: &dyn Fn(&(Placement, Vec<f64>)) -> bool| {
        // The first of equals, as a stable sort gives it.
        seen.iter().filter(|entry| fits(entry)).fold(None::<(Placement, f64)>, |best, (placement, over)| {
            let length = measure(over);
            match best {
                Some((_, known)) if known <= length => best,
                _ => Some((*placement, length)),
            }
        })
    };
    least(&|over| over.get(1).copied().unwrap_or(0.0), &|(_, over)| over.first().is_some_and(|main| *main <= 0.0))
        .or_else(|| {
            least(&|over| over.iter().filter(|length| **length > 0.0).sum(), &|(placement, _)| {
                !main || same_axis(*placement) || is_vertical(placement.side)
            })
        })
        .map_or(first, |(placement, _)| placement)
}

/// The whole way: `offset`, `flip`, `shift`, `size`, the origin and `hide`.
pub fn place(wish: &Wish, anchor: Rect, size: (f64, f64), window: Rect) -> Placed {
    let placement = flip(wish, anchor, size, window);
    let vertical = is_vertical(placement.side);
    let from = beside(anchor, size, placement, wish.offset, wish.rtl);
    let out = overflow(from, size, window, wish.padding);
    let (mut x, mut y) = from;
    let moves_x = wish.avoid == Avoid::Shift || vertical;
    let moves_y = wish.avoid == Avoid::Shift || !vertical;
    if moves_x {
        x = clamp(x, x + out.left, x - out.right);
    }
    if moves_y {
        y = clamp(y, y + out.top, y - out.bottom);
    }
    if wish.avoid == Avoid::Flip {
        // `limitShift`: never past the ends of the anchor.
        if vertical {
            x = x.max(anchor.x - size.0).min(anchor.right().max(anchor.x - size.0));
        } else {
            y = y.max(anchor.y - size.1).min(anchor.bottom().max(anchor.y - size.1));
        }
        (x, y) = limit_across(placement.side, anchor, size, wish.offset, (x, y));
    }

    let out = overflow((x, y), size, window, wish.padding);
    let most = (size.0 - out.left - out.right, size.1 - out.top - out.bottom);
    let (wide, high) = if vertical {
        let end = placement.align == Some(if wish.rtl { Align::Start } else { Align::End });
        (if end { out.left } else { out.right }, out.on(placement.side))
    } else {
        (out.on(placement.side), if placement.align == Some(Align::End) { out.top } else { out.bottom })
    };
    let available_width = if moves_x { most.0 } else { most.0.min(size.0 - wide) };
    let available_height = if moves_y { most.1 } else { most.1.min(size.1 - high) };

    let moved = if vertical { x - from.0 } else { y - from.1 };
    let across = if moved.abs() <= 1.0 {
        let from_end = (placement.align == Some(Align::Start)) == (vertical && wish.rtl);
        if from_end { Origin::End } else { Origin::Start }
    } else {
        // Where an arrow would stand: across from the middle of the anchor.
        let (length, middle) = if vertical {
            (size.0, anchor.x + anchor.width / 2.0 - x)
        } else {
            (size.1, anchor.y + anchor.height / 2.0 - y)
        };
        Origin::At(clamp(middle, 0.0, length))
    };
    let along = if wish.avoid == Avoid::Shift && vertical && (y - from.1).abs() > wish.offset {
        Origin::At(anchor.y + anchor.height / 2.0 - y)
    } else if matches!(placement.side, Side::Top | Side::Left) {
        Origin::Beyond(wish.offset)
    } else {
        Origin::At(-wish.offset)
    };

    let gone = overflow((anchor.x, anchor.y), (anchor.width, anchor.height), window, Sides::default());
    let anchor_hidden = gone.top - anchor.height >= 0.0
        || gone.bottom - anchor.height >= 0.0
        || gone.left - anchor.width >= 0.0
        || gone.right - anchor.width >= 0.0;
    let origin = if vertical { (across, along) } else { (along, across) };
    Placed { x, y, placement, available_width, available_height, origin, anchor_hidden }
}

/// The other half of `limitShift`: away from the anchor no further than its offset.
fn limit_across(side: Side, anchor: Rect, size: (f64, f64), offset: f64, at: (f64, f64)) -> (f64, f64) {
    let (x, y) = at;
    match side {
        Side::Left => (clamp(x, anchor.x - size.0 - offset, anchor.right()), y),
        Side::Right => (clamp(x, anchor.x - size.0, anchor.right() + offset), y),
        Side::Top => (x, clamp(y, anchor.y - size.1 - offset, anchor.bottom())),
        Side::Bottom => (x, clamp(y, anchor.y - size.1, anchor.bottom() + offset)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Rect = Rect { x: 0.0, y: 0.0, width: 900.0, height: 640.0 };
    fn wish(placement: Placement, avoid: Avoid) -> Wish {
        let offset = if avoid == Avoid::Shift { 4.0 } else { 10.0 };
        Wish { placement, offset, padding: Sides::all(12.0), avoid, rtl: false }
    }
    fn point(x: f64, y: f64) -> Rect {
        Rect { x, y, ..Rect::default() }
    }

    #[test]
    fn a_menu_opens_below_the_pointer() {
        let placed = place(&wish(Placement::BOTTOM_START, Avoid::Shift), point(302.0, 202.0), (210.0, 120.0), WINDOW);
        assert_eq!((placed.x, placed.y, placed.placement), (302.0, 206.0, Placement::BOTTOM_START));
        assert_eq!((placed.available_width, placed.available_height), (876.0, 616.0));
        assert_eq!((placed.origin.0.css(), placed.origin.1.css()), ("0%".into(), "-4px".into()));
        assert!(!placed.anchor_hidden);
    }

    #[test]
    fn a_menu_turns_at_the_right_and_moves_up_at_the_bottom() {
        let placed = place(&wish(Placement::BOTTOM_START, Avoid::Shift), point(890.0, 630.0), (210.0, 120.0), WINDOW);
        assert_eq!((placed.x, placed.y, placed.placement), (678.0, 508.0, Placement::BOTTOM_END));
    }

    #[test]
    fn a_submenu_changes_sides() {
        let trigger = Rect { x: 700.0, y: 100.0, width: 190.0, height: 32.0 };
        let placed = place(&wish(Placement::RIGHT_START, Avoid::Flip), trigger, (210.0, 120.0), WINDOW);
        assert_eq!((placed.x, placed.y, placed.placement), (480.0, 100.0, Placement::LEFT_START));
    }

    #[test]
    fn a_submenu_opens_upwards_at_the_bottom() {
        let trigger = Rect { x: 100.0, y: 600.0, width: 190.0, height: 32.0 };
        let placed = place(&wish(Placement::RIGHT_START, Avoid::Flip), trigger, (210.0, 120.0), WINDOW);
        assert_eq!((placed.x, placed.y, placed.placement), (300.0, 508.0, Placement::RIGHT_END));
    }
}
