// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/floating_pane/FloatingPaneMath.ts

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ResizeEdge {
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}
use ResizeEdge as Edge;

impl ResizeEdge {
    pub const ALL: [Self; 8] = [
        Self::Top, Self::Bottom, Self::Left, Self::Right, Self::TopLeft, Self::TopRight, Self::BottomLeft, Self::BottomRight,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Left => "left",
            Self::Right => "right",
            Self::TopLeft => "top-left",
            Self::TopRight => "top-right",
            Self::BottomLeft => "bottom-left",
            Self::BottomRight => "bottom-right",
        }
    }

    fn has_left(self) -> bool {
        matches!(self, Self::Left | Self::TopLeft | Self::BottomLeft)
    }
    fn has_right(self) -> bool {
        matches!(self, Self::Right | Self::TopRight | Self::BottomRight)
    }
    fn has_top(self) -> bool {
        matches!(self, Self::Top | Self::TopLeft | Self::TopRight)
    }
    fn has_bottom(self) -> bool {
        matches!(self, Self::Bottom | Self::BottomLeft | Self::BottomRight)
    }
}

impl From<Corner> for ResizeEdge {
    fn from(corner: Corner) -> Self {
        match corner {
            Corner::TopLeft => Self::TopLeft,
            Corner::TopRight => Self::TopRight,
            Corner::BottomRight => Self::BottomRight,
            Corner::BottomLeft => Self::BottomLeft,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct DragBounds {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FloatingPaneGeometry {
    pub viewport: Size,
    pub edge_padding: f64,
    pub top_inset: f64,
    pub aspect_ratio: f64,
    pub min_width: f64,
    pub max_width: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ResizeStart {
    pub edge: ResizeEdge,
    pub start_width: f64,
    pub pointer_start: Point,
    pub pane_start: Point,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FlingOptions {
    pub lookahead_seconds: f64,
    pub strong_velocity: f64,
    pub axis_velocity_floor: f64,
}

/// As in the source: what is no number, or has no room, becomes the least.
fn clamp(value: f64, min: f64, max: f64) -> f64 {
    if !value.is_finite() || max < min {
        return min;
    }
    value.min(max).max(min)
}

/// Halves go up, as with `Math.round`.
fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

pub fn get_pane_height(width: f64, aspect_ratio: f64) -> f64 {
    if !width.is_finite() || !aspect_ratio.is_finite() || aspect_ratio <= 0.0 {
        return 0.0;
    }
    round(width / aspect_ratio)
}

pub fn clamp_width(width: f64, geometry: &FloatingPaneGeometry) -> f64 {
    let FloatingPaneGeometry { viewport, edge_padding, top_inset, aspect_ratio, min_width, max_width } = *geometry;
    let available_width = (viewport.width - edge_padding * 2.0).max(0.0);
    let available_height = (viewport.height - edge_padding * 2.0 - top_inset).max(0.0);
    let ceiling = max_width.min(available_width).min(available_height * aspect_ratio).max(0.0);
    let floor = min_width.min(ceiling).max(0.0);
    clamp(round(width), floor, ceiling)
}

pub fn get_bounds_for_size(viewport: Size, size: Size, edge_padding: f64, top_inset: f64) -> DragBounds {
    let (min_x, min_y) = (edge_padding, top_inset + edge_padding);
    DragBounds {
        min_x,
        max_x: (viewport.width - size.width - edge_padding).max(min_x),
        min_y,
        max_y: (viewport.height - size.height - edge_padding).max(min_y),
    }
}

pub fn get_drag_bounds(geometry: &FloatingPaneGeometry, width: f64) -> DragBounds {
    let size = Size { width, height: get_pane_height(width, geometry.aspect_ratio) };
    get_bounds_for_size(geometry.viewport, size, geometry.edge_padding, geometry.top_inset)
}

pub fn clamp_point(point: Point, bounds: &DragBounds) -> Point {
    Point { x: clamp(point.x, bounds.min_x, bounds.max_x), y: clamp(point.y, bounds.min_y, bounds.max_y) }
}

pub fn get_corner_point(corner: Corner, bounds: &DragBounds) -> Point {
    let DragBounds { min_x, max_x, min_y, max_y } = *bounds;
    match corner {
        Corner::TopLeft => Point { x: min_x, y: min_y },
        Corner::TopRight => Point { x: max_x, y: min_y },
        Corner::BottomRight => Point { x: max_x, y: max_y },
        Corner::BottomLeft => Point { x: min_x, y: max_y },
    }
}

/// The corner a pane goes to when it is let go at `point` while it moves with `velocity`.
pub fn pick_corner_for_fling(point: Point, velocity: Point, bounds: &DragBounds, options: &FlingOptions) -> Corner {
    let seconds = options.lookahead_seconds;
    let ahead = Point { x: point.x + velocity.x * seconds, y: point.y + velocity.y * seconds };
    let projected = clamp_point(ahead, bounds);
    let is_strong = velocity.x.hypot(velocity.y) >= options.strong_velocity;
    let goes_far = |velocity: f64, projected: f64, min: f64, max: f64| {
        if is_strong && velocity.abs() >= options.axis_velocity_floor {
            velocity >= 0.0
        } else {
            projected >= (min + max) / 2.0
        }
    };
    let is_right = goes_far(velocity.x, projected.x, bounds.min_x, bounds.max_x);
    let is_bottom = goes_far(velocity.y, projected.y, bounds.min_y, bounds.max_y);
    match (is_bottom, is_right) {
        (false, false) => Corner::TopLeft,
        (false, true) => Corner::TopRight,
        (true, true) => Corner::BottomRight,
        (true, false) => Corner::BottomLeft,
    }
}

/// The new width, and where the pane then stands; its shape stays the same.
pub fn compute_resize(start: &ResizeStart, pointer: Point, geometry: &FloatingPaneGeometry) -> (f64, Point) {
    let ResizeStart { edge, start_width, pointer_start, pane_start } = *start;
    let ratio = geometry.aspect_ratio;
    let (delta_x, delta_y) = (pointer.x - pointer_start.x, pointer.y - pointer_start.y);
    let delta = match edge {
        Edge::Top => -delta_y * ratio,
        Edge::Bottom => delta_y * ratio,
        _ if edge.has_right() => delta_x,
        _ => -delta_x,
    };
    let width = clamp_width(start_width + delta, geometry);
    let applied = width - start_width;
    let offset = Point {
        x: pane_start.x - if edge.has_left() { applied } else { 0.0 },
        y: pane_start.y - if edge.has_top() { applied / ratio } else { 0.0 },
    };
    (width, clamp_point(offset, &get_drag_bounds(geometry, width)))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FreeResizeRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FreeResizeBounds {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FreeResizeStart {
    pub edge: ResizeEdge,
    pub pointer_start: Point,
    pub rect: FreeResizeRect,
}

/// The new start and size of one axis.
fn resize_axis(start: f64, size: f64, delta: f64, at_start: bool, (min, max): (f64, f64), min_size: f64) -> (f64, f64) {
    let end = start + size;
    if at_start {
        let next = clamp(start + delta, min, (end - min_size).max(min));
        (next, end - next)
    } else {
        (start, clamp(end + delta, (start + min_size).min(max), max) - start)
    }
}

/// Width and height change on their own.
pub fn compute_free_resize(start: &FreeResizeStart, pointer: Point, bounds: &FreeResizeBounds, min_size: Size) -> FreeResizeRect {
    let FreeResizeStart { edge, pointer_start, rect } = *start;
    let (mut x, mut width, mut y, mut height) = (rect.x, rect.width, rect.y, rect.height);
    if edge.has_left() || edge.has_right() {
        let delta = pointer.x - pointer_start.x;
        (x, width) = resize_axis(x, width, delta, edge.has_left(), (bounds.left, bounds.right), min_size.width);
    }
    if edge.has_top() || edge.has_bottom() {
        let delta = pointer.y - pointer_start.y;
        (y, height) = resize_axis(y, height, delta, edge.has_top(), (bounds.top, bounds.bottom), min_size.height);
    }
    FreeResizeRect { x, y, width, height }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GEOMETRY: FloatingPaneGeometry = FloatingPaneGeometry {
        viewport: Size { width: 900.0, height: 640.0 },
        edge_padding: 12.0,
        top_inset: 30.0,
        aspect_ratio: 16.0 / 9.0,
        min_width: 200.0,
        max_width: 700.0,
    };

    fn at(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    // Everything expected here was printed by the source's own functions.
    #[test]
    fn resizes() {
        let expected = "
            top 364 300 175.25 300 175 320 205
            top 200 300 267.5 300 290 320 90
            top 200 300 267.5 300 290 320 90
            bottom 276 300 200 300 200 320 155
            bottom 700 188 200 300 200 320 430
            bottom 700 188 200 300 200 320 430
            left 280 340 200 340 200 280 180
            left 700 12 200 10 200 610 180
            left 200 420 200 500 200 120 180
            right 360 300 200 300 200 360 180
            right 200 300 200 300 200 120 180
            right 700 188 200 300 200 590 180
            top-left 280 340 222.5 340 175 280 205
            top-left 700 12 42 10 290 610 90
            top-left 200 420 267.5 500 290 120 90
            top-right 360 300 177.5 300 175 360 205
            top-right 200 300 267.5 300 290 120 90
            top-right 700 188 42 300 290 590 90
            bottom-left 280 340 200 340 200 280 155
            bottom-left 700 12 200 10 200 610 430
            bottom-left 200 420 200 500 200 120 430
            bottom-right 360 300 200 300 200 360 155
            bottom-right 200 300 200 300 200 120 430
            bottom-right 700 188 200 300 200 590 430";
        let mut rows = expected.lines().skip(1).map(str::trim);
        let bounds = FreeResizeBounds { left: 10.0, top: 40.0, right: 890.0, bottom: 630.0 };
        let rect = FreeResizeRect { x: 300.0, y: 200.0, width: 320.0, height: 180.0 };
        let pointer_start = at(100.0, 100.0);
        for edge in ResizeEdge::ALL {
            for (x, y) in [(140.0, 75.0), (-600.0, 400.0), (1000.0, 1000.0)] {
                let start = ResizeStart { edge, start_width: 320.0, pointer_start, pane_start: at(300.0, 200.0) };
                let (width, offset) = compute_resize(&start, at(x, y), &GEOMETRY);
                let start = FreeResizeStart { edge, pointer_start, rect };
                let free = compute_free_resize(&start, at(x, y), &bounds, Size { width: 120.0, height: 90.0 });
                let FreeResizeRect { x: free_x, y: free_y, width: free_width, height: free_height } = free;
                let written = format!("{} {width} {} {} {free_x} {free_y} {free_width} {free_height}", edge.as_str(), offset.x, offset.y);
                assert_eq!(Some(written.as_str()), rows.next());
            }
        }
    }

    #[test]
    fn flings() {
        let bounds = get_drag_bounds(&GEOMETRY, 320.0);
        let options = FlingOptions { lookahead_seconds: 0.15, strong_velocity: 800.0, axis_velocity_floor: 120.0 };
        let corner = |point, velocity| pick_corner_for_fling(point, velocity, &bounds, &options);
        assert_eq!(corner(at(100.0, 100.0), at(0.0, 0.0)), Corner::TopLeft);
        assert_eq!(corner(at(700.0, 500.0), at(0.0, 0.0)), Corner::BottomRight);
        assert_eq!(corner(at(100.0, 100.0), at(2000.0, 10.0)), Corner::TopRight);
        assert_eq!(corner(at(700.0, 500.0), at(-900.0, -900.0)), Corner::TopLeft);
        assert_eq!(corner(at(437.0, 100.0), at(100.0, 900.0)), Corner::BottomRight);
        assert_eq!(corner(at(f64::NAN, 100.0), at(0.0, 0.0)), Corner::TopLeft);
    }

    #[test]
    fn widths() {
        assert_eq!([f64::NAN, 5000.0, 250.5].map(|width| clamp_width(width, &GEOMETRY)), [200.0, 700.0, 251.0]);
        assert_eq!(get_pane_height(321.0, 16.0 / 9.0), 181.0);
    }
}
