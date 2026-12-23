// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/scroll_manager/shared.ts and ScrollPosition.ts

use super::MessageWindow;
use base::Id;

/// Where a message stood on the screen, so that it can be put back there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnchorData {
    pub id: Id,
    pub offset_from_top: f64,
    pub offset_top: f64,
    pub offset_height: f64,
    pub clamped: bool,
}

/// `scrollTop`, `scrollHeight`, `offsetHeight`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollMetrics {
    pub scroll_top: f64,
    pub scroll_height: f64,
    pub offset_height: f64,
}

pub const BOTTOM_LOCK_TOLERANCE: f64 = 8.0;
pub const CENTRE_ALIGNMENT_LIFT: f64 = 8.0;
pub const MESSAGE_REVEAL_PADDING: f64 = 16.0;
pub const UNREAD_LOAD_TRIGGER_LIFT: f64 = 16.0;
const RESIZE_STICK_MIN_THRESHOLD: f64 = 64.0;
const DEFAULT_STICKY_TOLERANCE: f64 = 64.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollPinResult {
    pub distance_from_bottom: f64,
    pub is_at_bottom: bool,
    pub is_pinned: bool,
}

/// Whether the column holds on to its end. Once it does, 64 pixels do not yet tear it off.
pub fn evaluate_scroll_pinning(
    metrics: ScrollMetrics,
    tolerance: f64,
    was_pinned: bool,
    has_more_after: bool,
) -> ScrollPinResult {
    let distance = (metrics.scroll_height - metrics.offset_height - metrics.scroll_top).max(0.0);
    let is_at_bottom = distance <= tolerance;
    let sticks = was_pinned && distance <= DEFAULT_STICKY_TOLERANCE;
    ScrollPinResult {
        distance_from_bottom: distance,
        is_at_bottom,
        is_pinned: (is_at_bottom || sticks) && !has_more_after,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ContainerResizeShift {
    None,
    Pin,
    Shift(f64),
}

pub fn resolve_container_resize_shift(
    height_delta: f64,
    is_pinned: bool,
    edit_is_active: bool,
    state: ScrollMetrics,
) -> ContainerResizeShift {
    if height_delta == 0.0 {
        return ContainerResizeShift::None;
    }
    if is_pinned {
        return ContainerResizeShift::Pin;
    }
    if edit_is_active {
        return ContainerResizeShift::None;
    }
    let distance = (state.scroll_height - state.offset_height - state.scroll_top).max(0.0);
    if distance > (height_delta.abs() + BOTTOM_LOCK_TOLERANCE).max(RESIZE_STICK_MIN_THRESHOLD) {
        return ContainerResizeShift::None;
    }
    let max = (state.scroll_height - state.offset_height).max(0.0);
    ContainerResizeShift::Shift((state.scroll_top + height_delta).min(max).max(0.0))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InitialScrollIntent {
    SavedOffset(f64),
    UnreadBoundary,
    Bottom,
}

/// `is_voice`: a voice or stage channel; those never open at the first unread message.
pub fn resolve_initial_scroll_intent(
    is_voice: bool,
    remembered_scroll_top: Option<f64>,
    has_pending_unreads: bool,
) -> InitialScrollIntent {
    if has_pending_unreads && !is_voice {
        return InitialScrollIntent::UnreadBoundary;
    }
    remembered_scroll_top.map_or(InitialScrollIntent::Bottom, InitialScrollIntent::SavedOffset)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScrollRegion {
    None,
    Top,
    Bottom,
}

/// `JumpTypes`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum JumpType {
    #[default]
    Animated,
    Instant,
    None,
}

/// Where an animated jump into other messages starts, so that it comes from the right side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum JumpPreSnap {
    None,
    Start,
    End,
}

pub fn resolve_jump_pre_snap(
    target_id: Id,
    from_timestamp: Option<f64>,
    animate: bool,
    already_jumping: bool,
    reduced_motion: bool,
) -> JumpPreSnap {
    match from_timestamp {
        Some(from) if animate && !already_jumping && !reduced_motion => {
            if target_id.timestamp() > from { JumpPreSnap::Start } else { JumpPreSnap::End }
        }
        _ => JumpPreSnap::None,
    }
}

pub fn resolve_jump_pre_snap_origin(previous: &dyn MessageWindow, next: &dyn MessageWindow) -> Option<f64> {
    let oldest = previous.first()?;
    if next.last_id() == previous.last_id() || next.first() == Some(oldest) {
        return None;
    }
    Some(oldest.timestamp())
}

pub fn is_channel_start_jump_target(messages: &dyn MessageWindow, message_id: Option<Id>) -> bool {
    message_id.is_some_and(|id| id == messages.channel_id() && !messages.has(id))
}

/// The message a jump goes to: the one asked for, or the nearest that is there.
pub fn resolve_jump_target_id(messages: &dyn MessageWindow) -> Option<Id> {
    let jump = messages.jump();
    let destination = jump.destination_id.filter(|_| messages.ready())?;
    let at = |index: i64| usize::try_from(index).ok().and_then(|index| messages.id_at(index));
    if messages.has(destination) || (!messages.has_more_before() && destination == messages.channel_id()) {
        if jump.destination_offset == 0 {
            return Some(destination);
        }
        let index = messages.index_of(destination).map_or(-1, |index| index as i64);
        return Some(at(index + jump.destination_offset).unwrap_or(destination));
    }
    let mut all: Vec<Id> = (0..messages.len()).filter_map(|index| messages.id_at(index)).collect();
    all.push(destination);
    all.sort();
    let index = all.iter().position(|id| *id == destination)? as i64;
    let offset = if jump.destination_offset == 0 { 1 } else { jump.destination_offset };
    let get = |index: i64| usize::try_from(index).ok().and_then(|index| all.get(index)).copied();
    get(index + offset).or_else(|| get(index - 1))
}
