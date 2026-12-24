// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/ChannelIncomingMessageStateMachine.ts

#[derive(Clone, Copy, Debug, Default)]
pub struct ChannelIncomingMessageInput {
    pub has_nonce_match: bool,
    pub is_upload_placeholder: bool,
    pub has_more_after: bool,
    pub after_buffer_at_boundary: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelIncomingMessageDecision {
    CompleteUploadPlaceholder,
    ReplaceNonceMessage,
    IgnorePastVisibleWindow { should_clear_after_boundary: bool },
    AppendIncoming,
}

pub fn resolve_channel_incoming_message_decision(input: ChannelIncomingMessageInput) -> ChannelIncomingMessageDecision {
    use ChannelIncomingMessageDecision::*;
    if input.has_nonce_match && input.is_upload_placeholder {
        CompleteUploadPlaceholder
    } else if input.has_nonce_match {
        ReplaceNonceMessage
    } else if input.has_more_after {
        IgnorePastVisibleWindow { should_clear_after_boundary: input.after_buffer_at_boundary }
    } else {
        AppendIncoming
    }
}
