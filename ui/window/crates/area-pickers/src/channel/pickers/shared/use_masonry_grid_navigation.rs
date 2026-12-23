// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useMasonryGridNavigation.ts

use super::masonry_virtual_grid::MasonryTile;
use super::tile_flow_solver::Flow;
use state::input::keyboard_utils::is_keyboard_activation_key;
use std::rc::Rc;
use ui_base::utils::input_focus::is_quick_switcher_open;
use view::prelude::*;

/// Where the arrow leads: to the tile beside it, else to the nearest one of that lane.
fn next_tile(key: &str, from: usize, tiles: &[MasonryTile], flow: &Flow, columns: usize) -> Option<usize> {
    let at = flow.tiles.get(from)?;
    let selectable =
        || flow.tiles.iter().enumerate().zip(tiles).filter(|(_, tile)| tile.is_selectable).map(|(it, _)| it);
    let nearest = |column: usize, forward: bool| {
        let distance = |row: i32| if forward { row - at.row } else { at.row - row };
        let there = selectable().filter(|(_, tile)| tile.column == column && distance(tile.row) > 0);
        there.min_by_key(|(_, tile)| distance(tile.row)).map(|(index, _)| index)
    };
    let beside = |column: usize, forward: bool| {
        let same_row = selectable().find(|(_, tile)| tile.row == at.row && tile.column == column);
        same_row.map(|(index, _)| index).or_else(|| nearest(column, forward))
    };
    match key {
        "ArrowLeft" => beside(at.column.checked_sub(1)?, false),
        "ArrowRight" if at.column + 1 < columns => beside(at.column + 1, true),
        "ArrowUp" => nearest(at.column, false),
        "ArrowDown" => nearest(at.column, true),
        _ => None,
    }
}

fn is_field(event: &web::KeyboardEvent) -> bool {
    let target = event.target().and_then(|target| target.dyn_into::<HtmlElement>().ok());
    target.is_some_and(|target| {
        matches!(target.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT") || target.is_content_editable()
    })
}

/// Arrows and Enter move through the tiles while no field has the focus. Answers the tile they stand on.
pub fn use_masonry_grid_navigation(
    tiles: Rc<[MasonryTile]>,
    flow: Rc<Flow>,
    columns: usize,
    on_select: Option<Callback<Str>>,
    container: Ref<Option<HtmlElement>>,
) -> Option<Str> {
    let focused = use_state(|| None::<Str>);
    use_effect((tiles.clone(), flow.clone(), columns, on_select.clone()), move || {
        let focus_item = move |key: Str| {
            focused.set(Some(key.clone()));
            let element = container.get().and_then(|container| {
                let key = key.replace('\\', "\\\\").replace('"', "\\\"");
                container.query_selector(&format!("[data-grid-item=\"{key}\"]")).ok()?
            });
            if let Some(element) = element {
                let options = web::ScrollIntoViewOptions::new();
                options.set_block(web::ScrollLogicalPosition::Nearest);
                options.set_inline(web::ScrollLogicalPosition::Nearest);
                element.scroll_into_view_with_scroll_into_view_options(&options);
            }
        };
        Listener::new(&dom::window(), "keydown", move |event: web::KeyboardEvent| {
            let key = event.key();
            let is_activation = is_keyboard_activation_key(&key);
            let first = tiles.iter().find(|tile| tile.is_selectable);
            let Some(first) = first.filter(|_| !rx::untracked(is_quick_switcher_open) && !is_field(&event)) else {
                return;
            };
            if !is_activation
                && !matches!(key.as_str(), "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" | "Escape")
            {
                return;
            }
            let take = || {
                event.prevent_default();
                event.stop_propagation();
            };
            let current = rx::untracked(|| focused.get());
            if key == "Escape" {
                take();
                focused.set(None);
                return;
            }
            if let (true, Some(current), Some(on_select)) = (is_activation, &current, &on_select) {
                take();
                on_select.call(current.clone());
                return;
            }
            let index = current.and_then(|current| tiles.iter().position(|tile| tile.key == current));
            let Some(index) = index.filter(|index| *index < flow.tiles.len()) else {
                focus_item(first.key.clone());
                take();
                return;
            };
            if !is_activation {
                take();
            }
            if let Some(next) = next_tile(&key, index, &tiles, &flow, columns).and_then(|index| tiles.get(index)) {
                focus_item(next.key.clone());
            }
        })
    });
    focused.get()
}

#[test]
fn arrows() {
    use super::tile_flow_solver::{solve, FlowSettings};
    let tiles: Vec<_> =
        (0..4).map(|n| MasonryTile { key: n.to_string().into(), ratio: 1.0, is_selectable: true }).collect();
    let settings = FlowSettings { viewport_span: 232.0, lane_count: 2, spacing: 8.0, padding: 12.0, extra_height: 0.0 };
    let flow = solve(&[1.0, 2.0, 1.0, 1.0], &settings);
    let go = |key, from| next_tile(key, from, &tiles, &flow, 2);
    assert_eq!(
        [go("ArrowRight", 0), go("ArrowDown", 0), go("ArrowRight", 2), go("ArrowUp", 3)],
        [Some(1), Some(2), Some(3), Some(1)]
    );
    assert_eq!([go("ArrowLeft", 0), go("ArrowRight", 1), go("ArrowUp", 0), go("Enter", 0)], [None; 4]);
}
