// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/UseGuildListItemDragAndDrop.ts

use super::guild_list_item_props::{GuildListItemProps, OnGuildDrop};
use crate::layout::dnd::dnd_types::{DragItemType, GuildDragItem};
use crate::layout::dnd::guild_reorder_state_machine::{
    can_drop, select_intent, GuildReorderIndicator, GuildReorderIntent, GuildReorderTarget,
};
use ui_base::dnd::{
    get_empty_image, use_drag, use_drag_target_rect, use_drop, DragPreviewOptions, DragSpec, DropSpec, VerticalDropRect,
};
use view::prelude::*;

#[derive(Clone, PartialEq)]
pub struct GuildListItemDragAndDrop {
    pub combine_source_guild_id: Option<Str>,
    pub drop_indicator: Option<GuildReorderIndicator>,
    pub is_dragging: bool,
    pub drag_connector_ref: Callback<Option<web::Element>>,
    pub drop_connector_ref: Callback<Option<web::Element>>,
}

/// What is dragged from a row of the rail, what is dropped on it, and what the row shows meanwhile.
/// The source writes it twice: for a community and, in `GuildFolderItem.tsx`, for a folder.
pub fn use_rail_drag_and_drop(
    item: GuildDragItem,
    target: GuildReorderTarget,
    disable_drag: bool,
    item_ref: Ref<Option<HtmlElement>>,
    on_guild_drop: OnGuildDrop,
) -> GuildListItemDragAndDrop {
    // The indicator, and the community that would become a folder together with this one.
    let shown = use_state(|| (None::<GuildReorderIndicator>, None::<Str>));
    let target_rect = use_drag_target_rect(item_ref);
    let reset = move || shown.set((None, None));
    // The one that cannot be shown on this kind of row.
    let foreign = match target {
        GuildReorderTarget::Folder { .. } => GuildReorderIndicator::Combine,
        _ => GuildReorderIndicator::Inside,
    };
    let intent_at = with!((target) move |item: &GuildDragItem, y: f64, rect: web::DomRect| -> Option<GuildReorderIntent> {
        select_intent(item, &target, y, VerticalDropRect::from(&rect))
    });
    let (is_dragging, drag_connector_ref, preview) = use_drag((item.clone(), disable_drag), || {
        DragSpec::new(item.kind.as_str())
            .item(item)
            .can_drag(!disable_drag)
            .end(move |_, _| reset())
            .collect(|monitor| monitor.is_dragging())
    });
    use_effect(preview.clone(), move || {
        preview.connect_with(
            &get_empty_image(),
            DragPreviewOptions { capture_dragging_state: true, ..DragPreviewOptions::default() },
        );
    });
    let (is_over, drop_connector_ref) = use_drop((target.clone(), on_guild_drop.clone()), || {
        DropSpec::<GuildDragItem>::new([DragItemType::GuildItem.as_str(), DragItemType::GuildFolder.as_str()])
            .can_drop(with!((target) move |item, _| can_drop(&item, &target)))
            .hover(with!((target, intent_at) move |item, monitor| {
                if !can_drop(&item, &target) {
                    return reset();
                }
                let Some(at) = monitor.get_client_offset() else { return };
                let Some(rect) = target_rect.get() else { return };
                match intent_at(&item, at.y, rect).filter(|intent| intent.indicator != foreign) {
                    Some(intent) => shown.set((Some(intent.indicator), intent.combine_source_guild_id)),
                    None => reset(),
                }
            }))
            .drop(move |item, monitor| {
                if !monitor.can_drop() {
                    reset();
                    return None;
                }
                let node = item_ref.get()?;
                let at = monitor.get_client_offset()?;
                let result = intent_at(&item, at.y, node.get_bounding_client_rect()).map(|intent| intent.result);
                if let (Some(result), Some(on_guild_drop)) = (&result, &on_guild_drop) {
                    on_guild_drop.call((GuildDragItem::clone(&item), result.clone()));
                }
                reset();
                result
            })
            .collect(|monitor| monitor.is_over_shallow())
    });
    use_effect(is_over, move || {
        if !is_over {
            reset();
        }
    });
    let (drop_indicator, combine_source_guild_id) = shown.get();
    GuildListItemDragAndDrop {
        combine_source_guild_id,
        drop_indicator,
        is_dragging,
        drag_connector_ref,
        drop_connector_ref,
    }
}

pub fn use_guild_list_item_drag_and_drop(
    row: &GuildListItemProps,
    item_ref: Ref<Option<HtmlElement>>,
) -> GuildListItemDragAndDrop {
    let id: Str = row.guild.id.to_string().into();
    let item = GuildDragItem {
        kind: DragItemType::GuildItem,
        id: id.clone(),
        is_folder: false,
        folder_id: row.inside_folder_id,
    };
    let target = match row.inside_folder_id {
        None => GuildReorderTarget::TopLevelGuild { id },
        Some(folder_id) => GuildReorderTarget::FolderGuild { id, folder_id, is_terminal: row.is_last_inside_folder },
    };
    use_rail_drag_and_drop(item, target, row.disable_drag, item_ref, row.on_guild_drop.clone())
}
