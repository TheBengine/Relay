// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/shared/MasonryVirtualGrid.tsx

use super::compute_columns::MASONRY_TILE_SPACING_PX;
use super::tile_flow_solver::{solve, FlowSettings, TileBox};
use super::use_masonry_grid_navigation::use_masonry_grid_navigation;
use super::use_scroller_viewport::ViewportSize;
use std::rc::Rc;
use ui_base::utils::app_zoom::app_rem_scale;
use view::prelude::*;

const MASONRY_OVERSCAN_PX: f64 = 480.0;
pub const MASONRY_PADDING_PX: f64 = 12.0;
const MASONRY_SCROLL_CHUNK_PX: f64 = 128.0;

#[derive(Clone, Debug, PartialEq)]
pub struct MasonryTile {
    pub key: Str,
    /// How high it is for its width.
    pub ratio: f64,
    /// The arrows go there.
    pub is_selectable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShownTile {
    pub index: usize,
    pub coords: TileBox,
    pub is_focused: bool,
}

impl TileBox {
    pub fn style(self) -> Style {
        style! {
            "position" => "absolute",
            "left" => px(self.left),
            "width" => px(self.width),
            "top" => px(self.top),
            "height" => px(self.height),
        }
    }
}

/// Draws only the tiles near the visible part.
#[component]
pub fn MasonryVirtualGrid(
    tiles: Rc<[MasonryTile]>,
    columns: usize,
    viewport: ViewportSize,
    scroll_top: f64,
    on_select_item_key: Option<Callback<Str>>,
    render_item: Callback<ShownTile, Node>,
    on_content_size_change: Callback<Option<f64>>,
    /// Below the tiles, this high.
    #[default(Node::Empty)]
    extra: Node,
    #[default(0.0)] extra_height: f64,
) -> Node {
    let container = use_ref(|| None::<HtmlElement>);
    let rem_scale = app_rem_scale();
    let padding = MASONRY_PADDING_PX * rem_scale;
    let settings = FlowSettings {
        viewport_span: viewport.width,
        lane_count: columns,
        spacing: MASONRY_TILE_SPACING_PX * rem_scale,
        padding,
        extra_height,
    };
    let flow = use_memo((tiles.clone(), settings), || {
        let ratios: Vec<f64> = tiles.iter().map(|tile| tile.ratio).collect();
        Rc::new(solve(&ratios, &settings))
    });
    let start_chunk = (scroll_top / MASONRY_SCROLL_CHUNK_PX).floor();
    let end_chunk = ((scroll_top + viewport.height) / MASONRY_SCROLL_CHUNK_PX).ceil();
    let start = (start_chunk * MASONRY_SCROLL_CHUNK_PX - MASONRY_OVERSCAN_PX).max(0.0);
    let end = end_chunk * MASONRY_SCROLL_CHUNK_PX + MASONRY_OVERSCAN_PX;
    let focused = use_masonry_grid_navigation(tiles.clone(), flow.clone(), columns, on_select_item_key, container);
    let content_size = flow.content_height + padding * 3.0;
    use_effect((content_size, on_content_size_change.clone()), move || on_content_size_change.call(Some(content_size)));
    let shown = flow.window(start, end).into_iter().filter_map(|index| {
        let (tile, item) = (flow.tiles.get(index)?, tiles.get(index)?);
        let coords = TileBox { top: tile.at.top + padding, ..tile.at };
        Some(render_item.call(ShownTile { index, coords, is_focused: focused.as_ref() == Some(&item.key) }))
    });
    let below = flow.extra_in(start, end).map(|at| {
        let place = TileBox { top: at.top + padding, ..at }.style();
        jsx! {
            <div key="section-1" style={place.merge(style! { "pointer-events" => "none" })}
                data-flx="channel.pickers.masonry-virtual-grid.div--2">{extra}</div>
        }
    });
    let whole = style! {
        "position" => "relative",
        "width" => "100%",
        "height" => px(content_size),
        "pointer-events" => "none",
    };
    jsx! {
        <div ref={container} style={whole} data-flx="channel.pickers.masonry-virtual-grid.div">
            {shown.chain(below).collect::<Vec<_>>()}
        </div>
    }
}
