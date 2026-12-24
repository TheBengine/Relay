// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/ChannelMessagesLoadStateMachine.ts

#[derive(Clone, Copy, Debug, Default)]
pub struct ChannelMessagesLoadInput {
    pub is_before: bool,
    pub is_after: bool,
    pub has_jump: bool,
    pub was_ready: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelMessagesLoadMode {
    Replace,
    MergeBefore,
    MergeAfter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelMessagesLoadDecision {
    pub mode: ChannelMessagesLoadMode,
    pub prepend: bool,
    pub trim_top: bool,
    pub trim_bottom: bool,
    pub preserve_has_more_before: bool,
    pub preserve_has_more_after: bool,
}

pub fn resolve_channel_messages_load_decision(input: ChannelMessagesLoadInput) -> ChannelMessagesLoadDecision {
    let replaces = input.has_jump || !input.was_ready || (!input.is_before && !input.is_after);
    let before = !replaces && input.is_before;
    let after = !replaces && !input.is_before;
    ChannelMessagesLoadDecision {
        mode: match (before, after) {
            (true, _) => ChannelMessagesLoadMode::MergeBefore,
            (_, true) => ChannelMessagesLoadMode::MergeAfter,
            _ => ChannelMessagesLoadMode::Replace,
        },
        prepend: before,
        trim_top: after,
        trim_bottom: before,
        preserve_has_more_before: after,
        preserve_has_more_after: before,
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ChannelMessagesWindowInput {
    pub ready: bool,
    pub loading: bool,
    pub failed: bool,
    pub message_count: usize,
    pub has_more_before: bool,
    pub has_more_after: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelMessagesWindowPhase {
    Placeholder,
    Retry,
    Stream,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelMessagesWindowStatus {
    pub phase: ChannelMessagesWindowPhase,
    pub older_page_available: bool,
    pub newer_page_available: bool,
    pub needs_page: bool,
    pub retry_visible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelMessagesWindowBar {
    None,
    Retry,
    Present,
}

pub fn resolve_channel_messages_window_status(input: ChannelMessagesWindowInput) -> ChannelMessagesWindowStatus {
    let loaded = input.ready && (input.message_count > 0 || (!input.has_more_before && !input.has_more_after));
    let phase = if loaded {
        ChannelMessagesWindowPhase::Stream
    } else if input.failed {
        ChannelMessagesWindowPhase::Retry
    } else {
        ChannelMessagesWindowPhase::Placeholder
    };
    ChannelMessagesWindowStatus {
        phase,
        older_page_available: input.has_more_before,
        newer_page_available: input.has_more_after,
        needs_page: phase == ChannelMessagesWindowPhase::Placeholder && !input.loading,
        retry_visible: input.failed,
    }
}

pub fn select_channel_messages_filler_visible(reduced_motion: bool, scroll_manager_initialized: bool, ready: bool) -> bool {
    !reduced_motion || scroll_manager_initialized || ready
}

pub fn select_channel_messages_spacer_height(status: &ChannelMessagesWindowStatus, filler_height: f64) -> f64 {
    if status.older_page_available || status.newer_page_available {
        filler_height
    } else {
        0.0
    }
}

pub fn select_channel_messages_load_restores_trust(mode: ChannelMessagesLoadMode, is_after: bool, has_more_after: bool) -> bool {
    mode == ChannelMessagesLoadMode::Replace || (is_after && !has_more_after)
}

pub fn select_channel_messages_window_bar(status: &ChannelMessagesWindowStatus, restored_pending: bool) -> ChannelMessagesWindowBar {
    match status.phase {
        ChannelMessagesWindowPhase::Placeholder => ChannelMessagesWindowBar::None,
        ChannelMessagesWindowPhase::Retry => ChannelMessagesWindowBar::Retry,
        ChannelMessagesWindowPhase::Stream if status.retry_visible => ChannelMessagesWindowBar::Retry,
        ChannelMessagesWindowPhase::Stream if status.newer_page_available && !restored_pending => ChannelMessagesWindowBar::Present,
        ChannelMessagesWindowPhase::Stream => ChannelMessagesWindowBar::None,
    }
}
