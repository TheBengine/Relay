// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/floating_pane/FloatingPaneMath.ts

use super::PaneSize;
use crate::utils::js::round;

macro_rules! edges {
    ($($name:ident $text:literal $cursor:literal;)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum ResizeEdge { $($name),* }
        impl ResizeEdge {
            pub const ALL: [ResizeEdge; 8] = [$(Self::$name),*];
            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$name => $text),* }
            }
            /// `getResizeCursor`.
            pub const fn cursor(self) -> &'static str {
                match self { $(Self::$name => $cursor),* }
            }
        }
    };
}
edges! {
    Top "top" "n-resize";
    Bottom "bottom" "s-resize";
    Left "left" "w-resize";
    Right "right" "e-resize";
    TopLeft "top-left" "nwse-resize";
    TopRight "top-right" "nesw-resize";
    BottomLeft "bottom-left" "nesw-resize";
    BottomRight "bottom-right" "nwse-resize";
}
impl ResizeEdge {
    pub const fn has_top(self) -> bool {
        matches!(self, Self::Top | Self::TopLeft | Self::TopRight)
    }
    pub const fn has_bottom(self) -> bool {
        matches!(self, Self::Bottom | Self::BottomLeft | Self::BottomRight)
    }
    pub const fn has_left(self) -> bool {
        matches!(self, Self::Left | Self::TopLeft | Self::BottomLeft)
    }
    pub const fn has_right(self) -> bool {
        matches!(self, Self::Right | Self::TopRight | Self::BottomRight)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}
impl Corner {
    pub const fn edge(self) -> ResizeEdge {
        match self {
            Self::TopLeft => ResizeEdge::TopLeft,
            Self::TopRight => ResizeEdge::TopRight,
            Self::BottomRight => ResizeEdge::BottomRight,
            Self::BottomLeft => ResizeEdge::BottomLeft,
        }
    }
    pub const fn as_str(self) -> &'static str {
        self.edge().as_str()
    }
    pub fn parse(text: &str) -> Option<Self> {
        [Self::TopLeft, Self::TopRight, Self::BottomRight, Self::BottomLeft].into_iter().find(|c| c.as_str() == text)
    }
    const fn of(is_bottom: bool, is_right: bool) -> Self {
        match (is_bottom, is_right) {
            (false, false) => Self::TopLeft,
            (false, true) => Self::TopRight,
            (true, true) => Self::BottomRight,
            (true, false) => Self::BottomLeft,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct DragBounds {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct FloatingPaneGeometry {
    pub viewport: PaneSize,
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
    pub pointer_start_x: f64,
    pub pointer_start_y: f64,
    pub pane_start_x: f64,
    pub pane_start_y: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FlingOptions {
    pub lookahead_seconds: f64,
    pub strong_velocity: f64,
    pub axis_velocity_floor: f64,
}

fn clamp(value: f64, min: f64, max: f64) -> f64 {
    if !value.is_finite() || max < min { min } else { value.min(max).max(min) }
}

pub fn get_pane_height(width: f64, aspect_ratio: f64) -> f64 {
    if !width.is_finite() || !aspect_ratio.is_finite() || aspect_ratio <= 0.0 {
        return 0.0;
    }
    round(width / aspect_ratio)
}

pub fn clamp_width(width: f64, geometry: &FloatingPaneGeometry) -> f64 {
    let available_width = (geometry.viewport.width - geometry.edge_padding * 2.0).max(0.0);
    let available_height = (geometry.viewport.height - geometry.edge_padding * 2.0 - geometry.top_inset).max(0.0);
    let max = geometry.max_width.min(available_width).min(available_height * geometry.aspect_ratio).max(0.0);
    let min = geometry.min_width.min(max).max(0.0);
    if width.is_finite() { clamp(round(width), min, max) } else { min }
}

pub fn get_bounds_for_size(viewport: PaneSize, size: PaneSize, edge_padding: f64, top_inset: f64) -> DragBounds {
    let min_x = edge_padding;
    let min_y = top_inset + edge_padding;
    DragBounds {
        min_x,
        max_x: min_x.max(viewport.width - size.width - edge_padding),
        min_y,
        max_y: min_y.max(viewport.height - size.height - edge_padding),
    }
}

pub fn get_drag_bounds(geometry: &FloatingPaneGeometry, width: f64) -> DragBounds {
    let size = PaneSize { width, height: get_pane_height(width, geometry.aspect_ratio) };
    get_bounds_for_size(geometry.viewport, size, geometry.edge_padding, geometry.top_inset)
}

pub fn clamp_point(point: Point, bounds: &DragBounds) -> Point {
    Point { x: clamp(point.x, bounds.min_x, bounds.max_x), y: clamp(point.y, bounds.min_y, bounds.max_y) }
}

pub fn get_corner_point(corner: Corner, bounds: &DragBounds) -> Point {
    let edge = corner.edge();
    Point {
        x: if edge.has_left() { bounds.min_x } else { bounds.max_x },
        y: if edge.has_top() { bounds.min_y } else { bounds.max_y },
    }
}

/// The corner a pane flies to when it is let go at `point` with `velocity` (px per second).
pub fn pick_corner_for_fling(point: Point, velocity: Point, bounds: &DragBounds, options: &FlingOptions) -> Corner {
    let ahead = options.lookahead_seconds;
    let projected =
        clamp_point(Point { x: point.x + velocity.x * ahead, y: point.y + velocity.y * ahead }, bounds);
    let is_strong = velocity.x.hypot(velocity.y) >= options.strong_velocity;
    let side = |velocity: f64, projected: f64, min: f64, max: f64| {
        if is_strong && velocity.abs() >= options.axis_velocity_floor {
            velocity >= 0.0
        } else {
            projected >= (min + max) / 2.0
        }
    };
    Corner::of(
        side(velocity.y, projected.y, bounds.min_y, bounds.max_y),
        side(velocity.x, projected.x, bounds.min_x, bounds.max_x),
    )
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct ResizeResult {
    pub width: f64,
    pub offset: Point,
}

/// A pane that keeps its proportions: pulled at a corner only the way across counts.
pub fn compute_resize(
    start: &ResizeStart,
    pointer_x: f64,
    pointer_y: f64,
    geometry: &FloatingPaneGeometry,
) -> ResizeResult {
    let (edge, aspect_ratio) = (start.edge, geometry.aspect_ratio);
    let delta_x = pointer_x - start.pointer_start_x;
    let delta_y = pointer_y - start.pointer_start_y;
    let raw_width_delta = match edge {
        ResizeEdge::Top => -delta_y * aspect_ratio,
        ResizeEdge::Bottom => delta_y * aspect_ratio,
        _ if edge.has_right() => delta_x,
        _ => -delta_x,
    };
    let width = clamp_width(start.start_width + raw_width_delta, geometry);
    let width_delta = width - start.start_width;
    let height_delta = width_delta / aspect_ratio;
    let offset = Point {
        x: start.pane_start_x + if edge.has_left() { -width_delta } else { 0.0 },
        y: start.pane_start_y + if edge.has_top() { -height_delta } else { 0.0 },
    };
    ResizeResult { width, offset: clamp_point(offset, &get_drag_bounds(geometry, width)) }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct FreeResizeRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct FreeResizeBounds {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FreeResizeStart {
    pub edge: ResizeEdge,
    pub pointer_start_x: f64,
    pub pointer_start_y: f64,
    pub rect: FreeResizeRect,
}

/// Along one axis: where it starts and how long it is afterwards.
fn resize_axis(
    (start, size): (f64, f64),
    delta: f64,
    grows_at_start: bool,
    (min, max): (f64, f64),
    min_size: f64,
) -> (f64, f64) {
    let end = start + size;
    if grows_at_start {
        let next = clamp(start + delta, min, min.max(end - min_size));
        return (next, end - next);
    }
    (start, clamp(end + delta, max.min(start + min_size), max) - start)
}

/// A pane of any proportions.
pub fn compute_free_resize(
    start: &FreeResizeStart,
    pointer_x: f64,
    pointer_y: f64,
    bounds: &FreeResizeBounds,
    min_size: PaneSize,
) -> FreeResizeRect {
    let FreeResizeStart { edge, rect, .. } = *start;
    let (mut across, mut down) = ((rect.x, rect.width), (rect.y, rect.height));
    if edge.has_left() || edge.has_right() {
        let delta = pointer_x - start.pointer_start_x;
        across = resize_axis(across, delta, edge.has_left(), (bounds.left, bounds.right), min_size.width);
    }
    if edge.has_top() || edge.has_bottom() {
        let delta = pointer_y - start.pointer_start_y;
        down = resize_axis(down, delta, edge.has_top(), (bounds.top, bounds.bottom), min_size.height);
    }
    FreeResizeRect { x: across.0, y: down.0, width: across.1, height: down.1 }
}
