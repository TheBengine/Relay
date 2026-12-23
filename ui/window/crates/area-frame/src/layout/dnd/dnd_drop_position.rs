// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/dnd/DndDropPosition.ts

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DropSide {
    Before,
    After,
    Center,
}

/// `edge_threshold` of a half: there is no middle.
pub fn compute_vertical_drop_position(client_y: f64, top: f64, bottom: f64, edge_threshold: f64) -> DropSide {
    let height = bottom - top;
    let offset = client_y - top;
    if edge_threshold >= 0.5 {
        return if offset < height / 2.0 { DropSide::Before } else { DropSide::After };
    }
    let threshold = height * edge_threshold;
    if offset < threshold {
        DropSide::Before
    } else if offset > height - threshold {
        DropSide::After
    } else {
        DropSide::Center
    }
}

pub fn compute_horizontal_drop_position(client_x: f64, left: f64, right: f64) -> DropSide {
    if client_x - left < (right - left) / 2.0 {
        DropSide::Before
    } else {
        DropSide::After
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical() {
        let at = |y, edge| compute_vertical_drop_position(y, 100.0, 140.0, edge);
        assert_eq!([at(119.0, 0.5), at(120.0, 0.5)], [DropSide::Before, DropSide::After]);
        assert_eq!(
            [at(109.0, 0.25), at(110.0, 0.25), at(130.0, 0.25), at(131.0, 0.25)],
            [DropSide::Before, DropSide::Center, DropSide::Center, DropSide::After]
        );
    }

    #[test]
    fn horizontal() {
        assert_eq!(compute_horizontal_drop_position(9.0, 0.0, 20.0), DropSide::Before);
        assert_eq!(compute_horizontal_drop_position(10.0, 0.0, 20.0), DropSide::After);
    }
}
