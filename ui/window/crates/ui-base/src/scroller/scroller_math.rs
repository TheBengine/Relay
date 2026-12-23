// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/scroller/ScrollerMath.ts

use crate::utils::slider_math::clamp;
use view::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollAxis {
    #[default]
    Vertical,
    Horizontal,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisScrollMetrics {
    pub viewport_size: f64,
    pub content_size: f64,
    pub scroll_position: f64,
    pub max_scroll_position: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollbarThumbState {
    pub has_track: bool,
    pub thumb_size: f64,
    pub thumb_offset: f64,
    pub track_size: f64,
    pub max_scroll_position: f64,
}

impl ScrollAxis {
    pub fn is_vertical(self) -> bool {
        self == ScrollAxis::Vertical
    }

    /// The one of the two that lies along this axis.
    pub fn pick<T>(self, x: T, y: T) -> T {
        if self.is_vertical() { y } else { x }
    }

    pub fn metrics(self, element: &web::Element) -> AxisScrollMetrics {
        let viewport_size = f64::from(self.pick(element.client_width(), element.client_height()));
        let content_size = f64::from(self.pick(element.scroll_width(), element.scroll_height()));
        AxisScrollMetrics {
            viewport_size,
            content_size,
            scroll_position: self.scroll_position(element),
            max_scroll_position: (content_size - viewport_size).max(0.0),
        }
    }

    pub fn scroll_position(self, element: &web::Element) -> f64 {
        if self.is_vertical() { dom::scroll_top(element) } else { dom::scroll_left(element) }
    }

    pub fn set_scroll_position(self, element: &web::Element, value: f64) {
        if self.is_vertical() {
            dom::set_scroll_top(element, value);
        } else {
            dom::set_scroll_left(element, value);
        }
    }

    pub fn offset_size(self, element: &HtmlElement) -> f64 {
        f64::from(self.pick(element.offset_width(), element.offset_height()))
    }

    /// How far a box and a pointer are apart along this axis.
    pub fn pointer_in(self, element: &web::Element, event: &web::MouseEvent) -> f64 {
        let rect = element.get_bounding_client_rect();
        self.pick(dom::client_x(event) - rect.left(), dom::client_y(event) - rect.top())
    }
}

pub fn calculate_thumb_state(
    metrics: AxisScrollMetrics,
    min_thumb_size: f64,
    force_track: bool,
    track_size_override: Option<f64>,
) -> ScrollbarThumbState {
    let AxisScrollMetrics { viewport_size, content_size, scroll_position, max_scroll_position } = metrics;
    let has_overflow = max_scroll_position > 0.0;
    let track_size =
        track_size_override.filter(|size| size.is_finite()).map_or(viewport_size, |size| size.max(0.0));
    if !(force_track || has_overflow) || track_size <= 0.0 {
        return ScrollbarThumbState { track_size, max_scroll_position, ..Default::default() };
    }
    if !has_overflow {
        return ScrollbarThumbState {
            has_track: true,
            thumb_size: track_size,
            thumb_offset: 0.0,
            track_size,
            max_scroll_position,
        };
    }
    let thumb_size = clamp(viewport_size / content_size * track_size, min_thumb_size, track_size);
    let travel_range = (track_size - thumb_size).max(0.0);
    ScrollbarThumbState {
        has_track: true,
        thumb_size,
        thumb_offset: travel_range * clamp(scroll_position / max_scroll_position, 0.0, 1.0),
        track_size,
        max_scroll_position,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metrics(viewport_size: f64, content_size: f64, scroll_position: f64) -> AxisScrollMetrics {
        let max_scroll_position = (content_size - viewport_size).max(0.0);
        AxisScrollMetrics { viewport_size, content_size, scroll_position, max_scroll_position }
    }

    #[test]
    fn the_thumb_follows_the_position() {
        let thumb = calculate_thumb_state(metrics(100.0, 400.0, 150.0), 24.0, false, Some(80.0));
        assert_eq!((thumb.thumb_size, thumb.thumb_offset), (24.0, 28.0));
        assert!(!calculate_thumb_state(metrics(100.0, 100.0, 0.0), 24.0, false, None).has_track);
        assert_eq!(calculate_thumb_state(metrics(100.0, 100.0, 0.0), 24.0, true, None).thumb_size, 100.0);
    }
}
