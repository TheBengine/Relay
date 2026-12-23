// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/shared/useVirtualPickerGrid.ts

use super::picker_row_layout::get_row_window;
use super::picker_rows::{PickerRow, Same};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use ui_base::scroller::{Glide, Reveal, ScrollerHandle};
use view::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PickerListMetrics {
    pub origin: f64,
    pub viewport_height: f64,
    pub grid_width: f64,
}

pub fn use_picker_list_metrics(scroller: ScrollerHandle, row_list: Ref<Option<HtmlElement>>) -> PickerListMetrics {
    let metrics = use_state(PickerListMetrics::default);
    use_layout_effect(Always, move || {
        let (Some(list), Some(scroller)) = (row_list.get(), scroller.viewport()) else { return };
        let above = list.get_bounding_client_rect().top() - scroller.get_bounding_client_rect().top();
        metrics.set(PickerListMetrics {
            origin: (above + f64::from(scroller.scroll_top()) + 0.5).floor(),
            viewport_height: f64::from(scroller.client_height()),
            grid_width: f64::from(list.client_width()),
        });
    });
    metrics.get()
}

/// Row and column among the rows with items; -1: none.
pub type Place = (i32, i32);
pub type Hovered<T> = (Option<Rc<T>>, Option<Place>);

pub struct GridOptions<T> {
    pub rows: Same<[PickerRow<T>]>,
    pub row_offsets: Same<[f64]>,
    pub scroller: ScrollerHandle,
    pub scroll_top: f64,
    pub row_height_px: f64,
    pub list_metrics: PickerListMetrics,
    pub lead_rows: usize,
    pub rendered_count: usize,
}

struct Laid<T> {
    item_rows: Vec<Same<[Rc<T>]>>,
    sections: Rc<[usize]>,
    row_indexes: Vec<i32>,
    row_starts: Vec<usize>,
    category_row_indexes: HashMap<Str, usize>,
}

pub struct VirtualPickerGrid<T: 'static> {
    /// How many items each row has.
    pub sections: Rc<[usize]>,
    pub row_window: Range<usize>,
    pub content_height: f64,
    pub hovered: State<Option<Rc<T>>>,
    pub selected: State<Place>,
    pub should_scroll_on_selection: State<bool>,
    pub handle_selection_change: Callback<(Place, bool)>,
    pub handle_hover: Callback<Hovered<T>>,
    pub handle_category_click: Callback<Str>,
    laid: Same<Laid<T>>,
}

impl<T> VirtualPickerGrid<T> {
    /// Which row of items stands in `row` of all rows.
    pub fn row_index(&self, row: usize) -> i32 {
        self.laid.row_indexes.get(row).copied().unwrap_or(-1)
    }
    pub fn select_at(&self) -> impl Fn(Place) -> Option<Rc<T>> + Clone + 'static {
        let laid = self.laid.clone();
        move |place| item_at(&laid, place)
    }
}

fn item_at<T>(laid: &Laid<T>, (row, column): Place) -> Option<Rc<T>> {
    laid.item_rows.get(usize::try_from(row).ok()?)?.get(usize::try_from(column).ok()?).cloned()
}

pub fn use_virtual_picker_grid<T: PartialEq + 'static>(options: GridOptions<T>) -> VirtualPickerGrid<T> {
    let GridOptions { rows, row_offsets, scroller, scroll_top, row_height_px, list_metrics, lead_rows, rendered_count } =
        options;
    let hovered = use_state(|| None::<Rc<T>>);
    let selected = use_state(|| (-1, -1));
    let should_scroll_on_selection = use_state(|| false);
    let laid = use_memo(rows.clone(), || {
        let mut laid = Laid {
            item_rows: Vec::new(),
            sections: Rc::new([]),
            row_indexes: Vec::with_capacity(rows.len()),
            row_starts: Vec::new(),
            category_row_indexes: HashMap::new(),
        };
        for (index, row) in rows.iter().enumerate() {
            laid.row_indexes.push(laid.item_rows.len() as i32);
            match row {
                PickerRow::Items { items, .. } => {
                    laid.row_starts.push(index);
                    laid.item_rows.push(items.clone());
                }
                PickerRow::Header(row) => {
                    laid.category_row_indexes.insert(row.category.clone(), index);
                }
            }
        }
        laid.sections = laid.item_rows.iter().map(|items| items.len()).collect();
        Same(Rc::new(laid))
    });
    let origin = list_metrics.origin;
    let handle_category_click = use_callback(
        (laid.clone(), origin, row_offsets.clone()),
        with!((laid, row_offsets) move |category: Str| {
            let offset = laid.category_row_indexes.get(&category).and_then(|index| row_offsets.get(*index));
            if let Some(offset) = offset {
                scroller.scroll_to(origin + offset, Glide::JUMP);
            }
        }),
    );
    let handle_selection_change = use_callback(
        laid.clone(),
        with!((laid) move |(place, should_scroll): (Place, bool)| {
            if place.0 < 0 || place.1 < 0 {
                return;
            }
            selected.set(place);
            should_scroll_on_selection.set(should_scroll);
            if let Some(item) = item_at(&laid, place) {
                hovered.set(Some(item));
            }
        }),
    );
    let handle_hover = use_callback(
        handle_selection_change.clone(),
        with!((handle_selection_change) move |(item, place): Hovered<T>| {
            let has_item = item.is_some();
            hovered.set(item);
            if let Some(place) = place.filter(|_| has_item) {
                handle_selection_change.call((place, false));
            }
        }),
    );
    let place = selected.get();
    let is_hovering = hovered.with(Option::is_some);
    use_effect(
        (rendered_count, place, is_hovering, handle_selection_change.clone()),
        with!((handle_selection_change) move || {
            if rendered_count > 0 && place == (0, 0) && !is_hovering {
                handle_selection_change.call(((0, 0), false));
            }
        }),
    );
    let should_scroll = should_scroll_on_selection.get();
    use_effect(
        (should_scroll, place.0, laid.clone(), row_offsets.clone(), origin, row_height_px),
        with!((laid, row_offsets) move || {
            if !should_scroll {
                return;
            }
            let index = usize::try_from(place.0).ok().and_then(|row| laid.row_starts.get(row));
            if let Some(offset) = index.and_then(|index| row_offsets.get(*index)) {
                let start = origin + offset;
                scroller.reveal_range(start, start + row_height_px, Reveal::default());
            }
        }),
    );
    VirtualPickerGrid {
        sections: laid.sections.clone(),
        row_window: get_row_window(&row_offsets, scroll_top - origin, list_metrics.viewport_height, lead_rows),
        content_height: row_offsets.last().copied().unwrap_or(0.0),
        hovered,
        selected,
        should_scroll_on_selection,
        handle_selection_change,
        handle_hover,
        handle_category_click,
        laid,
    }
}
