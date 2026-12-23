// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/notification/utils/AutoAckVisibility.ts

use base::constants::channel_constants::channel_types;
use base::Id;

#[derive(Clone, Copy, Debug)]
pub struct TextChatVisibleForAutoAckOptions<'a> {
    pub channel_id: Id,
    pub channel_type: Option<u32>,
    pub is_guild_voice_call_expanded: bool,
    /// The call that fills the screen: `guild-voice:<channel>` or `dm-call:<channel>`.
    pub active_voice_call_fullscreen_scope_key: Option<&'a str>,
}

/// `isGuildVoiceLikeChannelType`
pub fn is_guild_voice_like_channel_type(kind: u32) -> bool {
    matches!(kind, channel_types::GUILD_VOICE | channel_types::GUILD_STAGE_VOICE)
}

/// `getGuildVoiceCallExpansionKey` of CompactVoiceCallHeight.ts
pub fn get_guild_voice_call_expansion_key(channel_id: Id) -> String {
    format!("guild-voice:{channel_id}")
}

fn is_voice_call_fullscreen_scope_for_channel(channel_id: Id, scope_key: Option<&str>) -> bool {
    scope_key.is_some_and(|key| {
        key == get_guild_voice_call_expansion_key(channel_id) || key.strip_prefix("dm-call:") == Some(&channel_id.to_string())
    })
}

pub fn is_text_chat_visible_for_auto_ack(options: TextChatVisibleForAutoAckOptions) -> bool {
    if is_voice_call_fullscreen_scope_for_channel(options.channel_id, options.active_voice_call_fullscreen_scope_key) {
        return false;
    }
    !options.channel_type.is_some_and(is_guild_voice_like_channel_type) || !options.is_guild_voice_call_expanded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_behind_a_call() {
        let visible = |kind, expanded, scope| {
            is_text_chat_visible_for_auto_ack(TextChatVisibleForAutoAckOptions {
                channel_id: Id(5),
                channel_type: kind,
                is_guild_voice_call_expanded: expanded,
                active_voice_call_fullscreen_scope_key: scope,
            })
        };
        assert!(visible(Some(channel_types::GUILD_TEXT), true, Some("dm-call:6")));
        assert!(!visible(Some(channel_types::DM), false, Some("dm-call:5")));
        assert!(!visible(Some(channel_types::GUILD_VOICE), false, Some("guild-voice:5")));
        assert!(!visible(Some(channel_types::GUILD_STAGE_VOICE), true, None));
        assert!(visible(Some(channel_types::GUILD_VOICE), false, None) && visible(None, true, None));
    }
}
