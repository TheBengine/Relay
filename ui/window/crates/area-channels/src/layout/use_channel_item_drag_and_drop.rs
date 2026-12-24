// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/ChannelItem.tsx: dragging a row and dropping something on it

use super::channel_reorder_state_machine::{
    can_channel_drop_on_target, select_channel_reorder_resolution, ChannelReorderIndicator, ChannelReorderTarget,
};
use base::{Id, Permissions};
use host::log::Logger;
use shared::dnd_types::{DragItem, DragItemType, DropResult};
use state::member::guild_member_commands::{self, MemberUpdateParams};
use state::permissions::permission::On;
use state::permissions::permission_utils;
use state::slots::{self, JoinVoice};
use base::wire;
use state::{channels, permission, users, Channel};
use ui_base::dnd::{get_empty_image, use_drag, use_drop, DragPreviewOptions, DragSpec, DropSpec, VerticalDropRect};
use std::rc::Rc;
use view::prelude::*;

const LOG: Logger = Logger::new("ChannelItem");

#[derive(Clone, PartialEq)]
pub struct ChannelItemDragAndDrop {
    pub is_dragging: bool,
    pub is_over: bool,
    pub drop_indicator: Option<ChannelReorderIndicator>,
    pub drag_ref: Callback<Option<web::Element>>,
    pub drop_ref: Callback<Option<web::Element>>,
}

/// Brings a person dropped on a voice channel there.
fn move_to_voice_channel(item: &DragItem, guild: Id, channel: Id) {
    let allowed = permission().can(Permissions::MOVE_MEMBERS, On::either(None, Some(guild)));
    let Some(user) = item.user_id.filter(|_| allowed && item.current_channel_id != Some(channel)) else { return };
    if users().get_current_user().is_some_and(|me| me.id == user) {
        return slots::JOIN_VOICE.call(JoinVoice { guild, channel, skip_confirm: true });
    }
    if let Some(target) = channels().get_channel(channel) {
        if !permission_utils::can(Permissions::CONNECT, user, &*target, None, None) {
            return;
        }
    }
    let there = MemberUpdateParams { channel_id: wire::Field::Is(channel), ..Default::default() };
    view::spawn(async move {
        if let Err(error) = guild_member_commands::update(guild, user, there).await {
            LOG.error(format!("{user} was not moved to {channel}: {error}"));
        }
    });
}

pub fn use_channel_item_drag_and_drop(
    guild: Id,
    channel: &Rc<Channel>,
    can_drag: bool,
    on_channel_drop: Option<Callback<(DragItem, DropResult)>>,
    on_drag_state_change: Option<Callback<Option<DragItem>>>,
) -> ChannelItemDragAndDrop {
    let row = use_ref(|| None::<web::Element>);
    let drop_indicator = use_state(|| None::<ChannelReorderIndicator>);
    let is_voice = channel.is_voice_like();
    let item = DragItem {
        kind: if channel.is_guild_category() { DragItemType::Category } else { DragItemType::Channel },
        id: channel.id,
        channel_type: channel.kind,
        parent_id: channel.parent_id,
        guild_id: guild,
        user_id: None,
        current_channel_id: None,
    };
    let target =
        ChannelReorderTarget { id: channel.id, channel_type: channel.kind, parent_id: channel.parent_id, guild_id: guild };
    let (is_dragging, drag_ref, preview) = use_drag((item, can_drag, on_drag_state_change.clone()), || {
        let told = on_drag_state_change.clone();
        DragSpec::new(item.kind.as_str())
            .item_with(move |_| {
                if let Some(told) = &told {
                    told.call(Some(item));
                }
                Rc::new(item)
            })
            .can_drag(can_drag)
            .end(move |_, _| {
                if let Some(told) = &on_drag_state_change {
                    told.call(None);
                }
                drop_indicator.set(None);
            })
            .collect(|monitor| monitor.is_dragging())
    });
    use_effect(preview.clone(), move || {
        preview.connect_with(
            &get_empty_image(),
            DragPreviewOptions { capture_dragging_state: true, ..DragPreviewOptions::default() },
        );
    });
    let resolve = move |item: &DragItem, y: f64| {
        let rect = row.get()?.get_bounding_client_rect();
        Some(select_channel_reorder_resolution(item, &target, y, VerticalDropRect::from(&rect)))
    };
    let (is_over, connect_drop) = use_drop((target, is_voice, on_channel_drop.clone()), || {
        let kinds = [DragItemType::Channel, DragItemType::Category, DragItemType::VoiceParticipant];
        DropSpec::<DragItem>::new(kinds.map(DragItemType::as_str))
            .can_drop(move |item, _| can_channel_drop_on_target(&item, &target))
            .hover(move |item, monitor| {
                let resolution = monitor.get_client_offset().and_then(|at| resolve(&item, at.y));
                if let Some(resolution) = resolution {
                    drop_indicator.set(resolution.indicator);
                }
            })
            .drop(move |item, monitor| {
                drop_indicator.set(None);
                if !monitor.can_drop() {
                    return None;
                }
                if item.kind == DragItemType::VoiceParticipant && is_voice {
                    move_to_voice_channel(&item, guild, target.id);
                    return None;
                }
                let result = resolve(&item, monitor.get_client_offset()?.y)?.result?;
                if let Some(on_channel_drop) = &on_channel_drop {
                    on_channel_drop.call((*item, result));
                }
                Some(result)
            })
            .collect(|monitor| monitor.is_over_shallow())
    });
    use_effect(is_over, move || {
        if !is_over {
            drop_indicator.set(None);
        }
    });
    let drop_ref = use_callback((), move |node: Option<web::Element>| {
        row.set(node.clone());
        connect_drop.call(node);
    });
    ChannelItemDragAndDrop { is_dragging, is_over, drop_indicator: drop_indicator.get(), drag_ref, drop_ref }
}
