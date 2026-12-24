// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/dnd/DndDropPosition.ts

use super::drop_geometry::RelativePosition;
use super::XYCoord;
use view::web::DomRect;

pub fn compute_horizontal_drop_position(at: XYCoord, rect: &DomRect) -> RelativePosition {
    let width = rect.right() - rect.left();
    if at.x - rect.left() < width / 2.0 { RelativePosition::Before } else { RelativePosition::After }
}
