// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/read_state/utils/AutoAckPredicate.ts

#[derive(Clone, Copy, Debug, Default)]
pub struct AutoAckConditions {
    pub channel_active: bool,
    pub window_focused: bool,
    pub at_bottom: bool,
    pub text_chat_visible: bool,
    pub manual_ack: bool,
    pub blocking_modal_open: bool,
}

pub fn should_auto_ack(c: AutoAckConditions) -> bool {
    c.channel_active && c.window_focused && c.at_bottom && c.text_chat_visible && !c.manual_ack && !c.blocking_modal_open
}
