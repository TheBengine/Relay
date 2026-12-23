// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/{DropIndicator,NullSpaceDropIndicator}.tsx

use super::channel_reorder_state_machine::ChannelReorderIndicator;
use css::{DropIndicator as styles, NullSpaceDropIndicator as null_space};
use shared::dnd_types::{DragItem, DragItemType, DropPosition, DropResult, DropTarget};
use ui_base::dnd::{use_drop, DropSpec, RelativePosition};
use view::prelude::*;

#[component]
pub fn DropIndicator(indicator: ChannelReorderIndicator) -> Node {
    let place = match indicator.position {
        RelativePosition::Before => styles::dropIndicatorTop,
        RelativePosition::After => styles::dropIndicatorBottom,
    };
    let valid = if indicator.is_valid { styles::dropIndicatorValid } else { styles::dropIndicatorInvalid };
    jsx! { <div className={cx![styles::dropIndicator, place, valid]} data-flx="app.drop-indicator.drop-indicator" /> }
}

/// Above the first or below the last category, where a channel belongs to none.
#[component]
pub fn NullSpaceDropIndicator(is_dragging_anything: bool, on_channel_drop: Callback<(DragItem, DropResult)>, bottom: bool) -> Node {
    let ((is_over, can_drop), drop_ref) = use_drop((on_channel_drop.clone(), bottom), move || {
        DropSpec::<DragItem>::new([DragItemType::Channel.as_str(), DragItemType::Category.as_str()])
            .drop(move |item, _| {
                let (target, position) = match bottom {
                    false => (DropTarget::Top, DropPosition::Before),
                    true => (DropTarget::Bottom, DropPosition::After),
                };
                let result = DropResult { target, position, target_parent_id: None };
                on_channel_drop.call((*item, result));
                Some(result)
            })
            .collect(|monitor| (monitor.is_over_shallow(), monitor.can_drop()))
    });
    let dragging = if is_dragging_anything { null_space::containerDragging } else { null_space::containerNotDragging };
    let visible = is_over && can_drop && is_dragging_anything;
    jsx! {
        <div ref={drop_ref} className={cx![null_space::container, dragging]} data-flx="app.null-space-drop-indicator.container">
            <div className={cx![null_space::indicator, if visible { null_space::indicatorVisible } else { null_space::indicatorHidden }]}
                data-flx="app.null-space-drop-indicator.indicator" />
        </div>
    }
}
