// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/dnd/ChannelReorderStateMachine.ts

use base::constants::channel_constants::channel_types;
use base::rules::guild::is_voice_like;
use base::Id;
use shared::dnd_types::{DragItem, DragItemType, DropPosition, DropResult, DropTarget};
use ui_base::dnd::{get_vertical_drop_target_height, resolve_vertical_drop_edge, RelativePosition, VerticalDropRect};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ChannelReorderTarget {
    pub id: Id,
    pub channel_type: u32,
    pub parent_id: Option<Id>,
    pub guild_id: Id,
}

/// The line above or below a row; red when it cannot be dropped there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ChannelReorderIndicator {
    pub position: RelativePosition,
    pub is_valid: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ChannelReorderResolution {
    pub indicator: Option<ChannelReorderIndicator>,
    pub result: Option<DropResult>,
}

fn is_text_type(channel_type: u32) -> bool {
    use channel_types::*;
    matches!(channel_type, GUILD_TEXT | GUILD_ANNOUNCEMENT | GUILD_LINK | GUILD_FORUM | GUILD_MEDIA)
}

pub fn can_channel_drop_on_target(item: &DragItem, target: &ChannelReorderTarget) -> bool {
    let on_category = target.channel_type == channel_types::GUILD_CATEGORY;
    let on_voice = is_voice_like(target.channel_type);
    if item.id == target.id {
        return false;
    }
    match item.kind {
        DragItemType::VoiceParticipant => on_voice,
        DragItemType::Channel if is_voice_like(item.channel_type) => on_category || on_voice || is_text_type(target.channel_type),
        DragItemType::Channel => !on_voice,
        DragItemType::Category => target.parent_id.is_none() || on_category,
    }
}

pub fn select_channel_reorder_resolution(
    item: &DragItem,
    target: &ChannelReorderTarget,
    y: f64,
    target_rect: VerticalDropRect,
) -> ChannelReorderResolution {
    if get_vertical_drop_target_height(target_rect) <= 0.0 {
        return ChannelReorderResolution::default();
    }
    let edge = resolve_vertical_drop_edge(y, target_rect);
    let is_valid = can_channel_drop_on_target(item, target);
    let indicator = Some(ChannelReorderIndicator { position: edge, is_valid });
    if !is_valid {
        return ChannelReorderResolution { indicator, result: None };
    }
    if item.kind == DragItemType::VoiceParticipant {
        return ChannelReorderResolution::default();
    }
    let into_category = target.channel_type == channel_types::GUILD_CATEGORY && item.kind != DragItemType::Category;
    let (position, target_parent_id) = match edge {
        RelativePosition::Before => (DropPosition::Before, target.parent_id),
        RelativePosition::After if into_category => (DropPosition::Inside, Some(target.id)),
        RelativePosition::After => (DropPosition::After, target.parent_id),
    };
    let result = Some(DropResult { target: DropTarget::Channel(target.id), position, target_parent_id });
    ChannelReorderResolution { indicator, result }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kind: DragItemType, channel_type: u32) -> DragItem {
        let id = Id(1);
        DragItem { kind, id, channel_type, parent_id: None, guild_id: id, user_id: None, current_channel_id: None }
    }
    fn target(channel_type: u32, parent_id: Option<Id>) -> ChannelReorderTarget {
        ChannelReorderTarget { id: Id(2), channel_type, parent_id, guild_id: Id(1) }
    }
    const RECT: VerticalDropRect = VerticalDropRect { top: 0.0, bottom: 40.0 };

    #[test]
    fn a_channel_goes_into_the_category_below_its_middle() {
        let text = item(DragItemType::Channel, channel_types::GUILD_TEXT);
        let category = target(channel_types::GUILD_CATEGORY, None);
        let below = select_channel_reorder_resolution(&text, &category, 30.0, RECT).result.expect("may drop");
        assert_eq!((below.position, below.target_parent_id), (DropPosition::Inside, Some(Id(2))));
        let above = select_channel_reorder_resolution(&text, &category, 5.0, RECT).result.expect("may drop");
        assert_eq!((above.position, above.target_parent_id), (DropPosition::Before, None));
    }

    #[test]
    fn what_does_not_go_together_shows_a_red_line() {
        let voice = target(channel_types::GUILD_VOICE, None);
        let shown = select_channel_reorder_resolution(&item(DragItemType::Channel, channel_types::GUILD_TEXT), &voice, 30.0, RECT);
        assert_eq!(shown.result, None);
        assert_eq!(shown.indicator, Some(ChannelReorderIndicator { position: RelativePosition::After, is_valid: false }));
        let inside = target(channel_types::GUILD_TEXT, Some(Id(9)));
        assert!(!can_channel_drop_on_target(&item(DragItemType::Category, channel_types::GUILD_CATEGORY), &inside));
        let person = item(DragItemType::VoiceParticipant, 0);
        assert_eq!(select_channel_reorder_resolution(&person, &voice, 30.0, RECT), ChannelReorderResolution::default());
    }
}
