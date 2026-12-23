// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/IncomingCallPlacement.ts

// Without "banner", which only a telephone has.

use host::storage::{app, keys};
use serde::{Deserialize, Serialize};
use ui_base::panes::{get_bounds_for_size, DragBounds, PaneSize, Point};
use view::{dom, web};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IncomingCallMode {
    /// Stays where it is let go.
    Free,
    /// Goes to the nearest of six places.
    Snap,
}
impl IncomingCallMode {
    pub fn as_str(self) -> &'static str {
        match self {
            IncomingCallMode::Free => "free",
            IncomingCallMode::Snap => "snap",
        }
    }
}

const ANCHORS: [&str; 6] = ["top-left", "top-center", "top-right", "bottom-left", "bottom-center", "bottom-right"];
const DEFAULT_ANCHOR: &str = "top-center";
const FREE_MODE_MIN_WIDTH: f64 = 1280.0;
const FREE_MODE_MIN_HEIGHT: f64 = 720.0;
const EDGE_PADDING: f64 = 16.0;
const FLING_LOOKAHEAD_SECONDS: f64 = 0.2;

pub fn resolve_incoming_call_mode((width, height): (f64, f64)) -> IncomingCallMode {
    if width >= FREE_MODE_MIN_WIDTH && height >= FREE_MODE_MIN_HEIGHT { IncomingCallMode::Free } else { IncomingCallMode::Snap }
}

fn get_top_inset() -> f64 {
    let Some(root) = dom::document().document_element() else { return 0.0 };
    let classes = root.class_list();
    if !classes.contains("platform-native") || classes.contains("platform-macos") {
        return 0.0;
    }
    let styles = dom::window().get_computed_style(&root).ok().flatten();
    let height = styles.and_then(|styles| styles.get_property_value("--native-titlebar-height").ok()).unwrap_or_default();
    let parsed = view::js_sys::parse_float(&height);
    if parsed.is_finite() { parsed } else { 0.0 }
}

pub fn get_incoming_call_bounds((width, height): (f64, f64), card: &web::HtmlElement) -> DragBounds {
    let size = PaneSize { width: f64::from(card.offset_width()), height: f64::from(card.offset_height()) };
    get_bounds_for_size(PaneSize { width, height }, size, EDGE_PADDING, get_top_inset())
}

pub fn get_centred_point(bounds: &DragBounds) -> Point {
    Point { x: ((bounds.min_x + bounds.max_x) / 2.0).round(), y: ((bounds.min_y + bounds.max_y) / 2.0).round() }
}

pub fn get_anchor_point(anchor: &str, bounds: &DragBounds) -> Point {
    let x = if anchor.ends_with("left") {
        bounds.min_x
    } else if anchor.ends_with("right") {
        bounds.max_x
    } else {
        get_centred_point(bounds).x
    };
    Point { x, y: if anchor.starts_with("top") { bounds.min_y } else { bounds.max_y } }
}

/// `velocity` in pixels per second.
pub fn pick_anchor_for_release(point: Point, velocity: Point, bounds: &DragBounds) -> &'static str {
    let ahead = Point { x: point.x + velocity.x * FLING_LOOKAHEAD_SECONDS, y: point.y + velocity.y * FLING_LOOKAHEAD_SECONDS };
    let mut best = (DEFAULT_ANCHOR, f64::INFINITY);
    for anchor in ANCHORS {
        let target = get_anchor_point(anchor, bounds);
        let distance = (target.x - ahead.x).hypot(target.y - ahead.y);
        if distance < best.1 {
            best = (anchor, distance);
        }
    }
    best.0
}

pub fn read_stored_anchor() -> &'static str {
    let stored = app().get(keys::UI_INCOMING_CALL_ANCHOR);
    ANCHORS.into_iter().find(|anchor| stored.as_deref() == Some(*anchor)).unwrap_or(DEFAULT_ANCHOR)
}
pub fn store_anchor(anchor: &'static str) {
    app().set(keys::UI_INCOMING_CALL_ANCHOR, anchor);
}

#[derive(Serialize, Deserialize)]
struct StoredPoint {
    x: f64,
    y: f64,
}
pub fn read_stored_position() -> Option<Point> {
    let StoredPoint { x, y } = app().get_json(keys::UI_INCOMING_CALL_POSITION)?;
    (x.is_finite() && y.is_finite()).then_some(Point { x, y })
}
pub fn store_position(point: Point) {
    app().set_json(keys::UI_INCOMING_CALL_POSITION, &StoredPoint { x: point.x.round(), y: point.y.round() });
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUNDS: DragBounds = DragBounds { min_x: 16.0, max_x: 916.0, min_y: 16.0, max_y: 516.0 };

    #[test]
    fn thrown_to_the_nearest_place() {
        let still = Point { x: 0.0, y: 0.0 };
        assert_eq!(pick_anchor_for_release(Point { x: 20.0, y: 30.0 }, still, &BOUNDS), "top-left");
        assert_eq!(pick_anchor_for_release(Point { x: 470.0, y: 400.0 }, still, &BOUNDS), "bottom-center");
        assert_eq!(pick_anchor_for_release(Point { x: 470.0, y: 30.0 }, Point { x: 2000.0, y: 0.0 }, &BOUNDS), "top-right");
        assert_eq!(get_centred_point(&BOUNDS), Point { x: 466.0, y: 266.0 });
    }

    #[test]
    fn big_windows_are_free() {
        assert_eq!(resolve_incoming_call_mode((1280.0, 720.0)), IncomingCallMode::Free);
        assert_eq!(resolve_incoming_call_mode((1279.0, 900.0)), IncomingCallMode::Snap);
    }
}
