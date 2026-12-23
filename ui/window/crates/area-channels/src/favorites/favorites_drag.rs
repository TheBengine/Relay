// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/FavoritesChannelListContent.tsx: what is dragged there and where it lands

use crate::layout::channel_reorder_state_machine::ChannelReorderIndicator;
use base::Id;
use state::messaging::favorites::favorites;
use std::rc::Rc;
use ui_base::dnd::{
    get_empty_image, use_drag, use_drop, DragPreviewOptions, DragSpec, DropSpec, DropTargetMonitor, RelativePosition,
};
use view::prelude::*;

pub const FAVORITES_CHANNEL: &str = "favorites-channel";
pub const FAVORITES_CATEGORY: &str = "favorites-category";

#[derive(Clone, PartialEq, Debug)]
pub enum FavoriteDragItem {
    Channel { id: Id, parent: Option<Str> },
    Category(Str),
}

/// The upper or the lower half of `row`.
fn half_under_pointer(row: &web::Element, monitor: &DropTargetMonitor) -> Option<RelativePosition> {
    let rect = row.get_bounding_client_rect();
    let offset = monitor.get_client_offset()?.y - rect.top();
    Some(if offset < rect.height() / 2.0 { RelativePosition::Before } else { RelativePosition::After })
}

/// Before or after the item at `at`.
fn index_beside(at: usize, half: RelativePosition) -> usize {
    if half == RelativePosition::After { at + 1 } else { at }
}

fn land_on(target: &FavoriteDragItem, item: &FavoriteDragItem, half: RelativePosition) {
    match (target, item) {
        (FavoriteDragItem::Channel { id: target, parent }, FavoriteDragItem::Channel { id, .. }) if id != target => {
            let around = favorites().get_channels_in_category(parent.as_deref());
            if let Some(at) = around.iter().position(|one| one.channel_id == *target) {
                favorites().move_channel(*id, parent.clone(), index_beside(at, half));
            }
        }
        (FavoriteDragItem::Category(target), FavoriteDragItem::Category(id)) if id != target => {
            if let Some(at) = favorites().sorted_categories().iter().position(|one| one.id == *target) {
                favorites().move_category(id, index_beside(at, half));
            }
        }
        (FavoriteDragItem::Category(category), FavoriteDragItem::Channel { id, parent }) if parent.as_ref() != Some(category) => {
            let behind_all = favorites().get_channels_in_category(Some(category)).len();
            favorites().move_channel(*id, Some(category.clone()), behind_all);
        }
        _ => {}
    }
}

#[derive(Clone, PartialEq)]
pub struct FavoriteDragAndDrop {
    pub is_dragging: bool,
    /// What is above this row now.
    pub over: Option<&'static str>,
    pub drop_indicator: Option<ChannelReorderIndicator>,
    pub row_ref: Callback<Option<web::Element>>,
}

/// A row that can be dragged and that others can be dropped on.
pub fn use_favorite_drag_and_drop(own: FavoriteDragItem) -> FavoriteDragAndDrop {
    let row = use_ref(|| None::<web::Element>);
    let drop_indicator = use_state(|| None::<ChannelReorderIndicator>);
    let is_category = matches!(own, FavoriteDragItem::Category(_));
    let kind = if is_category { FAVORITES_CATEGORY } else { FAVORITES_CHANNEL };
    let (is_dragging, connect_drag, preview) = use_drag(own.clone(), || {
        DragSpec::new(kind)
            .item::<FavoriteDragItem>(Rc::new(own.clone()))
            .end(move |_, _| drop_indicator.set(None))
            .collect(|monitor| monitor.is_dragging())
    });
    use_effect(preview.clone(), move || preview.connect_with(&get_empty_image(), DragPreviewOptions::default()));
    let (over, connect_drop) = use_drop(own.clone(), || {
        let accepted: &[_] = if is_category { &[FAVORITES_CHANNEL, FAVORITES_CATEGORY] } else { &[FAVORITES_CHANNEL] };
        let target = own.clone();
        DropSpec::<FavoriteDragItem>::new(accepted)
            .hover(with!((own) move |item, monitor| {
                // A channel goes into a category, not beside it.
                let stands_beside = match &*item {
                    FavoriteDragItem::Category(_) => *item != own,
                    FavoriteDragItem::Channel { .. } => !is_category,
                };
                let half = row.get().filter(|_| stands_beside).and_then(|row| half_under_pointer(&row, monitor));
                match half {
                    Some(position) => drop_indicator.set(Some(ChannelReorderIndicator { position, is_valid: true })),
                    None if !stands_beside => drop_indicator.set(None),
                    None => {}
                }
            }))
            .drop(move |item, monitor| {
                drop_indicator.set(None);
                if let Some(half) = row.get().and_then(|row| half_under_pointer(&row, monitor)) {
                    land_on(&target, &item, half);
                }
            })
            .collect(|monitor| {
                let is_channel = monitor.get_item_type().is_some_and(|kind| kind == FAVORITES_CHANNEL);
                monitor.is_over().then_some(if is_channel { FAVORITES_CHANNEL } else { FAVORITES_CATEGORY })
            })
    });
    let shows_indicator = over == Some(kind);
    use_effect(shows_indicator, move || {
        if !shows_indicator {
            drop_indicator.set(None);
        }
    });
    let row_ref = use_callback((connect_drag.clone(), connect_drop.clone()), move |node: Option<web::Element>| {
        row.set(node.clone());
        connect_drag.call(node.clone());
        connect_drop.call(node);
    });
    FavoriteDragAndDrop { is_dragging, over, drop_indicator: drop_indicator.get(), row_ref }
}
