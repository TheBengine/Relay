// SPDX-License-Identifier: AGPL-3.0-or-later
// ui-base: features/ui/dnd/DropGeometry.ts

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct VerticalDropRect {
    pub top: f64,
    pub bottom: f64,
}
impl VerticalDropRect {
    pub fn height(self) -> f64 {
        self.bottom - self.top
    }
    fn offset(self, y: f64) -> f64 {
        (y - self.top).max(0.0).min(self.height())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VerticalDropZone {
    Before,
    After,
    Center,
}

pub fn resolve_vertical_drop_edge(y: f64, rect: VerticalDropRect) -> VerticalDropZone {
    if rect.offset(y) < rect.height() / 2.0 {
        VerticalDropZone::Before
    } else {
        VerticalDropZone::After
    }
}

pub fn resolve_vertical_drop_zone(y: f64, rect: VerticalDropRect, edge_threshold: f64) -> VerticalDropZone {
    if edge_threshold >= 0.5 {
        return resolve_vertical_drop_edge(y, rect);
    }
    let (height, offset) = (rect.height(), rect.offset(y));
    let threshold = height * edge_threshold;
    if offset < threshold {
        VerticalDropZone::Before
    } else if offset > height - threshold {
        VerticalDropZone::After
    } else {
        VerticalDropZone::Center
    }
}
