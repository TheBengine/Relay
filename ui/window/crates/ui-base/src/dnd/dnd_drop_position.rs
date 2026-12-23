// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/dnd/DndDropPosition.ts

use super::drop_geometry::{RelativePosition, ResolvedVerticalDropZone};
use super::XYCoord;
use view::web::DomRect;

/// `edge_threshold` 0.5: only before and after.
pub fn compute_vertical_drop_position(at: XYCoord, rect: &DomRect, edge_threshold: f64) -> ResolvedVerticalDropZone {
    let height = rect.bottom() - rect.top();
    let offset = at.y - rect.top();
    if edge_threshold >= 0.5 {
        return if offset < height / 2.0 { ResolvedVerticalDropZone::Before } else { ResolvedVerticalDropZone::After };
    }
    let threshold = height * edge_threshold;
    if offset < threshold {
        ResolvedVerticalDropZone::Before
    } else if offset > height - threshold {
        ResolvedVerticalDropZone::After
    } else {
        ResolvedVerticalDropZone::Center
    }
}

pub fn compute_horizontal_drop_position(at: XYCoord, rect: &DomRect) -> RelativePosition {
    let width = rect.right() - rect.left();
    if at.x - rect.left() < width / 2.0 { RelativePosition::Before } else { RelativePosition::After }
}
