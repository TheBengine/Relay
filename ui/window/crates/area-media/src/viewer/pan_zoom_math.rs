// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/media_modal/pan_zoom/PanZoomMath.ts

pub const MIN_ZOOM_SCALE: f64 = 1.0;
pub const DEFAULT_ZOOM_SCALE: f64 = 2.5;
pub const MAX_ZOOM_SCALE: f64 = 5.0;
pub const ZOOM_STEP: f64 = 1.25;
pub const ZOOM_STATE_EPSILON: f64 = 0.015;
pub const TAP_MOVE_THRESHOLD: f64 = 20.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub scale: f64,
    pub x: f64,
    pub y: f64,
}
impl Transform {
    pub const FITTED: Transform = Transform { scale: MIN_ZOOM_SCALE, x: 0.0, y: 0.0 };

    pub fn at(scale: f64, point: Point) -> Self {
        Self { scale, x: point.x, y: point.y }
    }
    pub fn point(self) -> Point {
        Point { x: self.x, y: self.y }
    }
    pub fn is_default(self) -> bool {
        [self.scale - MIN_ZOOM_SCALE, self.x, self.y].iter().all(|off| off.abs() <= ZOOM_STATE_EPSILON)
    }
    /// `buildPanZoomTransform`
    pub fn css(self) -> String {
        format!("translate3d({:.3}px, {:.3}px, 0) scale({:.5})", self.x, self.y, self.scale)
    }
    pub fn mix(self, to: Transform, progress: f64) -> Transform {
        let mix = |from: f64, to: f64| from + (to - from) * progress;
        Transform { scale: mix(self.scale, to.scale), x: mix(self.x, to.x), y: mix(self.y, to.y) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanZoomMetrics {
    pub viewport: (f64, f64),
    pub content: (f64, f64),
}

pub fn is_fit(scale: f64) -> bool {
    scale <= MIN_ZOOM_SCALE + ZOOM_STATE_EPSILON
}

/// Adding zero makes `-0` a `0`, so that it is not written with its sign.
fn clamp(value: f64, limit: f64) -> f64 {
    value.max(-limit).min(limit) + 0.0
}

pub fn clamp_scale(value: f64) -> f64 {
    value.clamp(MIN_ZOOM_SCALE, MAX_ZOOM_SCALE)
}

pub fn get_distance(a: Point, b: Point) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

pub fn get_centroid(a: Point, b: Point) -> Point {
    Point { x: (a.x + b.x) / 2.0, y: (a.y + b.y) / 2.0 }
}

pub fn clamp_pan_for_scale(point: Point, scale: f64, metrics: PanZoomMetrics) -> Point {
    if is_fit(scale) {
        return Point::default();
    }
    let limit = |content: f64, viewport: f64| ((content * scale - viewport) / 2.0).max(0.0);
    Point {
        x: clamp(point.x, limit(metrics.content.0, metrics.viewport.0)),
        y: clamp(point.y, limit(metrics.content.1, metrics.viewport.1)),
    }
}

/// Where the picture has to stand so that what is under `origin` stays there.
pub fn get_anchored_zoom_point(origin: Point, current: Transform, next_scale: f64, metrics: PanZoomMetrics) -> Point {
    let ratio = next_scale / current.scale.max(MIN_ZOOM_SCALE);
    let point = Point { x: origin.x - (origin.x - current.x) * ratio, y: origin.y - (origin.y - current.y) * ratio };
    clamp_pan_for_scale(point, next_scale, metrics)
}

#[cfg(test)]
mod tests {
    use super::*;

    const METRICS: PanZoomMetrics = PanZoomMetrics { viewport: (800.0, 600.0), content: (400.0, 500.0) };

    #[test]
    fn stays_inside_and_keeps_the_point_under_the_pointer() {
        assert_eq!(clamp_pan_for_scale(Point { x: 900.0, y: -900.0 }, 2.5, METRICS), Point { x: 100.0, y: -325.0 });
        assert_eq!(clamp_pan_for_scale(Point { x: 50.0, y: 50.0 }, 1.01, METRICS), Point::default());
        let point = get_anchored_zoom_point(Point { x: 20.0, y: -10.0 }, Transform::FITTED, 2.5, METRICS);
        assert_eq!(point, Point { x: -30.0, y: 15.0 });
    }

    #[test]
    fn written_as_the_source_does() {
        let written = Transform::at(2.5, clamp_pan_for_scale(Point { x: -0.0, y: 7.0 }, 2.5, METRICS)).css();
        assert_eq!(written, "translate3d(0.000px, 7.000px, 0) scale(2.50000)");
    }
}
