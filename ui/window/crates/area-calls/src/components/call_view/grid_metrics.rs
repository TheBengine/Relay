// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/VoiceGridLayoutMetrics.ts

const TILE_ASPECT_RATIO: f64 = 16.0 / 9.0;
const DEFAULT_GAP_PX: f64 = 12.0;
const DEFAULT_SIDE_PADDING_PX: f64 = 12.0;
const DEFAULT_VERTICAL_PADDING_PX: f64 = 14.0;
const MIN_TILE_WIDTH_PX: f64 = 220.0;
const COMPACT_MIN_TILE_WIDTH_PX: f64 = 148.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PackedLayout {
    pub columns: usize,
    pub rows: usize,
    pub visible_tile_count: usize,
}

pub fn row_count(tiles: usize, columns: usize) -> usize {
    tiles.div_ceil(columns.max(1)).max(1)
}

fn gap(count: usize, compact: bool, height: f64) -> f64 {
    match count {
        40.. => 4.0,
        24.. if compact => 5.0,
        24.. => 6.0,
        12.. if compact => 6.0,
        12.. => 8.0,
        6.. => 10.0,
        _ if compact => (height * 0.024).clamp(6.0, 10.0),
        _ => DEFAULT_GAP_PX,
    }
}

/// At the sides, above and below.
fn padding(width: f64, height: f64, compact: bool) -> (f64, f64) {
    if compact {
        return ((height * 0.02).clamp(6.0, 12.0), (height * 0.018).clamp(5.0, 10.0));
    }
    let side = if width <= 419.0 {
        6.0
    } else if width <= 759.0 {
        8.0
    } else {
        DEFAULT_SIDE_PADDING_PX
    };
    let vertical = if height <= 359.0 {
        8.0
    } else if height <= 519.0 {
        10.0
    } else {
        DEFAULT_VERTICAL_PADDING_PX
    };
    (side, vertical)
}

fn tile_width(count: usize, columns: usize, (width, height): (f64, f64), compact: bool) -> f64 {
    let rows = row_count(count, columns);
    let gap = gap(count, compact, height);
    let (side, vertical) = padding(width, height, compact);
    let across = (width - side * 2.0).max(0.0);
    let down = (height - vertical * 2.0).max(0.0);
    let column = ((across - gap * (columns - 1) as f64) / columns as f64).max(0.0);
    let row = ((down - gap * (rows - 1) as f64) / rows as f64).max(0.0);
    column.min(row * TILE_ASPECT_RATIO)
}

/// As many tiles as fit without growing too small, as large as they can be.
pub fn packed_layout(count: usize, size: (f64, f64), compact: bool) -> PackedLayout {
    let least = if compact { COMPACT_MIN_TILE_WIDTH_PX } else { MIN_TILE_WIDTH_PX };
    for visible in (1..=count).rev() {
        let mut best: Option<(f64, usize)> = None;
        for columns in 1..=visible {
            let width = tile_width(visible, columns, size, compact);
            let height = width / TILE_ASPECT_RATIO;
            if width >= least && height >= least / TILE_ASPECT_RATIO && best.is_none_or(|(widest, _)| width > widest) {
                best = Some((width, columns));
            }
        }
        if let Some((_, columns)) = best {
            return PackedLayout { columns, rows: row_count(visible, columns), visible_tile_count: visible };
        }
    }
    PackedLayout { columns: 1, rows: 1, visible_tile_count: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_fill_the_space() {
        let packed = |count, size| packed_layout(count, size, false);
        assert_eq!(packed(2, (1046.0, 899.0)), PackedLayout { columns: 1, rows: 2, visible_tile_count: 2 });
        assert_eq!(packed(2, (1600.0, 700.0)).columns, 2);
        assert_eq!(packed(5, (1600.0, 900.0)), PackedLayout { columns: 3, rows: 2, visible_tile_count: 5 });
        assert_eq!(packed(9, (300.0, 200.0)).visible_tile_count, 1);
        assert_eq!(packed(3, (100.0, 100.0)).visible_tile_count, 0);
    }
}
