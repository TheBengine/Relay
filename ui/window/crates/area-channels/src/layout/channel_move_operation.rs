// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/utils/ChannelMoveOperation.ts

use base::Id;
use shared::dnd_types::{DragItem, DropPosition, DropResult, DropTarget};
use state::channel::channel_ordering::{compute_position_from_preceding_sibling_id, sort_channels_for_ordering};
use state::channel::channel_organization::{is_category, is_text_channel};
use state::guild::guild_commands::ChannelMoveOperation;
use state::Channel;
use std::rc::Rc;

type Row = Rc<Channel>;

/// Behind the last channel of a category.
fn end_of_category(channels: &[Row], start: usize, category: Id) -> usize {
    let rest = channels.iter().skip(start + 1);
    start + 1 + rest.take_while(|channel| channel.parent_id == Some(category)).count()
}

fn find_current_preceding(channels: &[Row], channel: &Channel) -> Option<Id> {
    let index = channels.iter().position(|other| other.id == channel.id)?;
    channels.iter().take(index).rev().find(|other| other.parent_id == channel.parent_id).map(|other| other.id)
}

/// `None`: it would stand where it stands already, or cannot go there.
pub fn create_channel_move_operation(channels: &[Row], drag_item: &DragItem, drop: &DropResult) -> Option<ChannelMoveOperation> {
    let dragged = channels.iter().find(|channel| channel.id == drag_item.id)?;
    let ordered = sort_channels_for_ordering(channels);
    let moves_category = is_category(dragged);
    let moves_along = |channel: &Row| channel.id == dragged.id || moves_category && channel.parent_id == Some(dragged.id);
    let (block, base): (Vec<Row>, Vec<Row>) = ordered.iter().cloned().partition(moves_along);
    if block.is_empty() {
        return None;
    }
    let mut new_parent = if moves_category { None } else { drop.target_parent_id };
    let mut insert = match drop.target {
        DropTarget::Top => {
            new_parent = None;
            0
        }
        DropTarget::Bottom => {
            new_parent = None;
            base.len()
        }
        DropTarget::Channel(target) => {
            let index = base.iter().position(|channel| channel.id == target)?;
            let on_category = base.get(index).is_some_and(|channel| is_category(channel));
            match drop.position {
                DropPosition::Before => index,
                DropPosition::After if on_category => end_of_category(&base, index, target),
                DropPosition::After => index + 1,
                DropPosition::Inside if on_category => {
                    new_parent = Some(target);
                    end_of_category(&base, index, target)
                }
                DropPosition::Inside => return None,
            }
        }
    };
    // In a category text channels stand above voice channels.
    if let Some(parent) = new_parent {
        let siblings = || base.iter().enumerate().filter(|(_, channel)| channel.parent_id == Some(parent));
        if dragged.is_voice_like() {
            let last_text = siblings().filter(|(_, channel)| is_text_channel(channel)).map(|(index, _)| index).max();
            let above = last_text.or_else(|| base.iter().position(|channel| channel.id == parent));
            insert = insert.max(above.map_or(0, |index| index + 1));
        } else if is_text_channel(dragged) {
            let first_voice = siblings().find(|(_, channel)| channel.is_voice_like()).map(|(index, _)| index);
            insert = first_voice.map_or(insert, |first| insert.min(first));
        }
    }
    let preceding_sibling_id =
        base.iter().take(insert).rev().find(|channel| channel.parent_id == new_parent).map(|channel| channel.id);
    if dragged.parent_id == new_parent && find_current_preceding(&ordered, dragged) == preceding_sibling_id {
        return None;
    }
    let position = compute_position_from_preceding_sibling_id(&ordered, dragged.id, new_parent, preceding_sibling_id)?;
    Some(ChannelMoveOperation {
        channel_id: dragged.id,
        new_parent_id: new_parent,
        preceding_sibling_id,
        position: i32::try_from(position).ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::constants::channel_constants::channel_types::*;
    use shared::dnd_types::DragItemType;
    use base::wire;

    fn channel(id: u64, kind: u32, position: i32, parent: Option<u64>) -> Row {
        let channel = serde_json::json!({
            "id": id.to_string(), "guild_id": "1", "type": kind, "name": "x", "position": position,
            "parent_id": parent.map(|parent| parent.to_string()),
        });
        Rc::new(Channel::new(&serde_json::from_value::<wire::Channel>(channel).expect("a channel")))
    }
    fn list() -> Vec<Row> {
        vec![
            channel(10, GUILD_CATEGORY, 0, None),
            channel(11, GUILD_TEXT, 0, Some(10)),
            channel(12, GUILD_TEXT, 1, Some(10)),
            channel(13, GUILD_VOICE, 2, Some(10)),
            channel(20, GUILD_CATEGORY, 1, None),
            channel(21, GUILD_TEXT, 0, Some(20)),
        ]
    }
    fn dropped(id: u64, target: DropTarget, position: DropPosition, parent: Option<u64>) -> Option<(Option<Id>, Option<Id>)> {
        let item = DragItem {
            kind: DragItemType::Channel,
            id: Id(id),
            channel_type: 0,
            parent_id: None,
            guild_id: Id(1),
            user_id: None,
            current_channel_id: None,
        };
        let result = DropResult { target, position, target_parent_id: parent.map(Id) };
        let operation = create_channel_move_operation(&list(), &item, &result)?;
        Some((operation.new_parent_id, operation.preceding_sibling_id))
    }

    #[test]
    fn goes_where_it_is_dropped() {
        let on = |id: u64| DropTarget::Channel(Id(id));
        let at = |parent: u64, after: u64| Some((Some(Id(parent)), Some(Id(after))));
        assert_eq!(dropped(11, on(12), DropPosition::After, Some(10)), at(10, 12));
        assert_eq!(dropped(21, on(10), DropPosition::Inside, Some(10)), at(10, 12), "above the voice channels");
        assert_eq!(dropped(13, on(21), DropPosition::Before, Some(20)), at(20, 21), "below the text channels");
        assert_eq!(dropped(11, on(12), DropPosition::Before, Some(10)), None, "stands there already");
        assert_eq!(dropped(11, DropTarget::Top, DropPosition::Before, None), Some((None, None)));
        assert_eq!(dropped(10, DropTarget::Bottom, DropPosition::After, None), Some((None, Some(Id(20)))));
    }
}
