// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/hooks/useResizablePane.ts (sizes and how they are kept)

use super::ResizeEdge;
use crate::popover::PopoutResizePositionOffset;
use crate::theme::rem_from_px::rem_scale;
use crate::utils::{js::round, json};
use host::storage::app;
use view::prelude::*;
use view::web::{Document, DomRect};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct PaneSize {
    pub width: f64,
    pub height: f64,
}

/// The width goes in steps: so many columns of `step`, and `offset` around them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ResizablePaneWidthSnap {
    pub step: f64,
    pub offset: f64,
}

#[derive(Clone, Copy)]
pub(super) struct AnchorRect {
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
}
impl From<&DomRect> for AnchorRect {
    fn from(rect: &DomRect) -> Self {
        Self { left: rect.left(), right: rect.right(), top: rect.top(), bottom: rect.bottom() }
    }
}

/// `{"width":,"height":}` with two of JavaScript's longest numbers.
const SIZE_JSON_MAX_LENGTH: usize = 20 + 2 * 23;

fn clamp_dimension(value: f64, configured_min: f64, available: f64, snap: Option<ResizablePaneWidthSnap>) -> f64 {
    let max = available.floor().max(1.0);
    let min = configured_min.min(max);
    let requested = if value.is_finite() { round(value) } else { min };
    let bounded = requested.min(max).max(min);
    let Some(ResizablePaneWidthSnap { step, offset }) = snap.filter(|snap| snap.step > 0.0) else { return bounded };
    let fitted = offset + ((bounded - offset) / step).floor() * step;
    if fitted >= min {
        return fitted;
    }
    let raised = fitted + step;
    if raised <= max {
        raised
    } else if fitted > 0.0 {
        fitted
    } else {
        bounded
    }
}

pub(super) fn usable_zoom_factor(document: &Document) -> f64 {
    Some(rem_scale(document)).filter(|zoom| zoom.is_finite() && *zoom > 0.0).unwrap_or(1.0)
}

fn native_titlebar_bottom(document: &Document) -> f64 {
    let titlebar = document.query_selector("[data-native-titlebar]").ok().flatten();
    let rect = titlebar.map(|titlebar| titlebar.get_bounding_client_rect());
    rect.filter(|rect| rect.height() > 0.0 && rect.bottom() > 0.0).map_or(0.0, |rect| rect.bottom())
}

fn viewport_bounds(document: &Document, padding: f64) -> Option<AnchorRect> {
    let window = document.default_view()?;
    let number = |size: Result<JsValue, JsValue>| size.ok().and_then(|size| size.as_f64()).unwrap_or(0.0);
    let (x, y, width, height) = match window.visual_viewport() {
        Some(seen) => (seen.offset_left(), seen.offset_top(), seen.width(), seen.height()),
        None => (0.0, 0.0, number(window.inner_width()), number(window.inner_height())),
    };
    let left = x + padding;
    let top = y.max(native_titlebar_bottom(document)) + padding;
    Some(AnchorRect { left, right: left.max(x + width - padding), top, bottom: top.max(y + height - padding) })
}

/// How large it can be without leaving the window: when pulled at `edge`, the other side stays where it is.
fn maximum_size(document: &Document, padding: f64, anchor: Option<(ResizeEdge, AnchorRect)>) -> Option<PaneSize> {
    let zoom = usable_zoom_factor(document);
    let bounds = viewport_bounds(document, padding * zoom)?;
    let mut width = bounds.right - bounds.left;
    let mut height = bounds.bottom - bounds.top;
    if let Some((edge, rect)) = anchor {
        if edge.has_left() {
            width = rect.right - bounds.left;
        } else if edge.has_right() {
            width = bounds.right - rect.left;
        }
        if edge.has_top() {
            height = rect.bottom - bounds.top;
        } else if edge.has_bottom() {
            height = bounds.bottom - rect.top;
        }
    }
    Some(PaneSize { width: (width / zoom).max(1.0), height: (height / zoom).max(1.0) })
}

pub(super) fn clamp_size(
    size: PaneSize,
    min: PaneSize,
    snap: Option<ResizablePaneWidthSnap>,
    padding: f64,
    document: &Document,
    anchor: Option<(ResizeEdge, AnchorRect)>,
) -> PaneSize {
    let max = maximum_size(document, padding, anchor)
        .unwrap_or(PaneSize { width: f64::INFINITY, height: f64::INFINITY });
    PaneSize {
        width: clamp_dimension(size.width, min.width, max.width, snap),
        height: clamp_dimension(size.height, min.height, max.height, None),
    }
}

pub(super) fn position_offset(
    edge: ResizeEdge,
    start: PaneSize,
    next: PaneSize,
    zoom: f64,
) -> PopoutResizePositionOffset {
    PopoutResizePositionOffset {
        x: if edge.has_left() { (start.width - next.width) * zoom } else { 0.0 },
        y: if edge.has_top() { (start.height - next.height) * zoom } else { 0.0 },
    }
}

fn serialize(size: PaneSize) -> String {
    let number = |value: f64| json::stringify(&value.into());
    format!(r#"{{"width":{},"height":{}}}"#, number(size.width), number(size.height))
}

/// Only what we wrote ourselves counts, letter by letter.
fn parse(raw: &str) -> Option<PaneSize> {
    if raw.len() > SIZE_JSON_MAX_LENGTH {
        return None;
    }
    let stored = json::parse(raw)?;
    let number = |name| json::number_field(&stored, name).filter(|value| value.is_finite() && *value >= 0.0);
    let size = PaneSize { width: number("width")?, height: number("height")? };
    (serialize(size) == raw).then_some(size)
}

pub(super) fn read_stored(key: &str) -> Option<PaneSize> {
    let raw = app().get(key)?;
    let stored = parse(&raw);
    if stored.is_none() {
        app().remove(key);
        web::console::warn_1(&format!("ui.resizable_pane.invalid_persistence.removed: {key}").into());
    }
    stored
}

pub(super) fn store(key: &str, size: PaneSize) {
    app().set(key, serialize(size));
}
