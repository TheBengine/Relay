// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/TileFlowSolver.ts

//! Tiles of different heights in lanes, each put where the lanes are shortest; below them one part over the whole width.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TileBox {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub at: TileBox,
    pub row: i32,
    pub column: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlowSettings {
    pub viewport_span: f64,
    pub lane_count: usize,
    pub spacing: f64,
    /// Left and right.
    pub padding: f64,
    /// Of the part below; 0: there is none.
    pub extra_height: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flow {
    pub tiles: Vec<Tile>,
    tiles_bottom: f64,
    pub extra: Option<TileBox>,
    pub content_height: f64,
}

fn tallest(lanes: &[f64]) -> f64 {
    lanes.iter().copied().fold(0.0, f64::max)
}

/// `ratios`: how high each tile is for its width.
pub fn solve(ratios: &[f64], settings: &FlowSettings) -> Flow {
    let FlowSettings { viewport_span, lane_count, spacing, padding, extra_height } = *settings;
    let count = lane_count as f64;
    let lane_width = (viewport_span - padding * 2.0 - spacing * (count - 1.0)) / count;
    let mut lanes = vec![0.0; lane_count];
    let (mut row, mut previous_lane, mut tiles_bottom) = (0, 0, 0.0f64);
    let mut tiles = Vec::with_capacity(ratios.len());
    for ratio in ratios {
        let shortest = |best: (usize, f64), lane: (usize, f64)| if lane.1 < best.1 { lane } else { best };
        let Some((column, top)) = lanes.iter().copied().enumerate().reduce(shortest) else { break };
        if column < previous_lane {
            row += 1;
        }
        previous_lane = column;
        let height = lane_width * ratio;
        let left = lane_width * column as f64 + spacing * column as f64 + padding;
        tiles.push(Tile { at: TileBox { left, top, width: lane_width, height }, row, column });
        tiles_bottom = tiles_bottom.max(top + height);
        if let Some(lane) = lanes.get_mut(column) {
            *lane = top + height + spacing;
        }
    }
    let ceiling = tallest(&lanes);
    let extra = (extra_height > 0.0).then(|| {
        lanes.fill(ceiling + extra_height + spacing);
        let width = lane_width * count + spacing * (count - 1.0) + padding * 2.0;
        TileBox { left: 0.0, top: ceiling, width, height: extra_height + spacing }
    });
    let content_height = lanes.iter().map(|lane| lane - spacing).fold(0.0, f64::max);
    Flow { tiles, tiles_bottom, extra, content_height }
}

impl Flow {
    /// Which tiles stand between two heights.
    pub fn window(&self, start: f64, end: f64) -> Vec<usize> {
        if self.tiles.is_empty() || end < 0.0 || self.tiles_bottom < start {
            return Vec::new();
        }
        let is_in = |tile: &Tile| tile.at.top > start - tile.at.height && tile.at.top < end;
        self.tiles.iter().enumerate().filter(|(_, tile)| is_in(tile)).map(|(index, _)| index).collect()
    }
    pub fn extra_in(&self, start: f64, end: f64) -> Option<TileBox> {
        self.extra.filter(|extra| extra.top <= end && extra.top + extra.height >= start)
    }
}

#[test]
fn lanes() {
    let settings = FlowSettings { viewport_span: 232.0, lane_count: 2, spacing: 8.0, padding: 12.0, extra_height: 0.0 };
    let flow = solve(&[1.0, 2.0, 1.0, 1.0], &settings);
    let places: Vec<_> = flow.tiles.iter().map(|tile| (tile.at.left, tile.at.top, tile.row, tile.column)).collect();
    assert_eq!(places, [(12.0, 0.0, 0, 0), (120.0, 0.0, 0, 1), (12.0, 108.0, 1, 0), (120.0, 208.0, 1, 1)]);
    assert_eq!((flow.content_height, flow.extra), (308.0, None));
    assert_eq!((flow.window(0.0, 50.0), flow.window(201.0, 500.0)), (vec![0, 1], vec![2, 3]));
    let flow = solve(&[1.0], &FlowSettings { extra_height: 60.0, ..settings });
    assert_eq!(flow.extra.map(|extra| (extra.top, extra.width, extra.height)), Some((108.0, 232.0, 68.0)));
    assert_eq!(flow.content_height, 168.0);
}
