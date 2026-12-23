// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/dnd/DropGeometry.ts, features/ui/RelativePosition.ts

use view::web::DomRect;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RelativePosition {
    Before,
    After,
}
impl RelativePosition {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Before => "before",
            Self::After => "after",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ResolvedVerticalDropZone {
    Before,
    Center,
    After,
}
impl ResolvedVerticalDropZone {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Before => "before",
            Self::Center => "center",
            Self::After => "after",
        }
    }
}
impl From<RelativePosition> for ResolvedVerticalDropZone {
    fn from(edge: RelativePosition) -> Self {
        match edge {
            RelativePosition::Before => Self::Before,
            RelativePosition::After => Self::After,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct VerticalDropRect {
    pub top: f64,
    pub bottom: f64,
}
impl From<&DomRect> for VerticalDropRect {
    fn from(rect: &DomRect) -> Self {
        Self { top: rect.top(), bottom: rect.bottom() }
    }
}

pub fn get_vertical_drop_target_height(rect: VerticalDropRect) -> f64 {
    rect.bottom - rect.top
}

fn get_vertical_drop_offset(y: f64, rect: VerticalDropRect) -> f64 {
    (y - rect.top).max(0.0).min(get_vertical_drop_target_height(rect))
}

/// Whether the pointer is in the upper or lower half: `y` of `monitor.get_client_offset()`.
pub fn resolve_vertical_drop_edge(y: f64, rect: VerticalDropRect) -> RelativePosition {
    if get_vertical_drop_offset(y, rect) < get_vertical_drop_target_height(rect) / 2.0 {
        RelativePosition::Before
    } else {
        RelativePosition::After
    }
}

/// With a middle as well: `edge_threshold` is the part of the height that each edge takes.
pub fn resolve_vertical_drop_zone(y: f64, rect: VerticalDropRect, edge_threshold: f64) -> ResolvedVerticalDropZone {
    if edge_threshold >= 0.5 {
        return resolve_vertical_drop_edge(y, rect).into();
    }
    let height = get_vertical_drop_target_height(rect);
    let offset = get_vertical_drop_offset(y, rect);
    let threshold = height * edge_threshold;
    if offset < threshold {
        ResolvedVerticalDropZone::Before
    } else if offset > height - threshold {
        ResolvedVerticalDropZone::After
    } else {
        ResolvedVerticalDropZone::Center
    }
}
