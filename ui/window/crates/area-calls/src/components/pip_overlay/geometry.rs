// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/pip_overlay/shared.ts

use ui_base::panes::{
    clamp_width, compute_resize, get_corner_point, get_drag_bounds, pick_corner_for_fling, Corner, DragBounds, FlingOptions, FloatingPaneGeometry,
    PaneSize, Point, ResizeResult, ResizeStart,
};
use view::dom;

const PIP_ASPECT_RATIO: f64 = 16.0 / 9.0;
const PIP_MAX_VIEWPORT_FRACTION: f64 = 0.7;
const PIP_MIN_WIDTH: f64 = 240.0;
const EDGE_PADDING: f64 = 20.0;

/// The window without the title bar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Room {
    pub viewport: PaneSize,
    pub titlebar_height: f64,
}

impl Room {
    fn geometry(&self) -> FloatingPaneGeometry {
        let PaneSize { width, height } = self.viewport;
        FloatingPaneGeometry {
            viewport: self.viewport,
            edge_padding: EDGE_PADDING,
            top_inset: self.titlebar_height,
            aspect_ratio: PIP_ASPECT_RATIO,
            min_width: PIP_MIN_WIDTH,
            max_width: width.min(height * PIP_ASPECT_RATIO) * PIP_MAX_VIEWPORT_FRACTION,
        }
    }
    pub fn clamp_width(&self, width: f64) -> f64 {
        clamp_width(width, &self.geometry())
    }
    pub fn bounds(&self, width: f64) -> DragBounds {
        get_drag_bounds(&self.geometry(), width)
    }
    pub fn corner(&self, corner: Corner, width: f64) -> Point {
        get_corner_point(corner, &self.bounds(width))
    }
    pub fn corner_on_release(&self, at: Point, velocity: Point, width: f64) -> Corner {
        let options = FlingOptions { lookahead_seconds: 0.25, strong_velocity: 550.0, axis_velocity_floor: 180.0 };
        pick_corner_for_fling(at, velocity, &self.bounds(width), &options)
    }
    pub fn resize(&self, start: &ResizeStart, pointer: Point) -> ResizeResult {
        compute_resize(start, pointer.x, pointer.y, &self.geometry())
    }
}

pub fn get_titlebar_height() -> f64 {
    let Some(root) = dom::document().document_element() else { return 0.0 };
    let style = dom::window().get_computed_style(&root).ok().flatten();
    let raw = style.and_then(|style| style.get_property_value("--native-titlebar-height").ok()).unwrap_or_default();
    raw.trim().trim_end_matches("px").parse().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_of_the_pane() {
        let room = Room { viewport: PaneSize { width: 1440.0, height: 900.0 }, titlebar_height: 0.0 };
        assert_eq!(room.corner(Corner::BottomRight, 320.0), Point { x: 1100.0, y: 700.0 });
        assert_eq!((room.clamp_width(10.0), room.clamp_width(5000.0).round()), (240.0, 1008.0));
        let thrown = room.corner_on_release(Point { x: 1000.0, y: 650.0 }, Point { x: -900.0, y: 0.0 }, 320.0);
        assert_eq!(thrown, Corner::BottomLeft);
    }
}
