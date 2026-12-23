// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/AutocompleteTriggerPolicy.ts

named! {
    pub enum TriggerType {
        Mention = "mention",
        Channel = "channel",
        Emoji = "emoji",
        EmojiReaction = "emojiReaction",
        Command = "command",
        Meme = "meme",
        Gif = "gif",
        Sticker = "sticker",
        CommandArgMention = "commandArgMention",
        CommandArg = "commandArg",
    }
}

/// Without a list every trigger is allowed.
pub fn is_autocomplete_trigger_allowed(trigger_type: TriggerType, allowed_triggers: Option<&[TriggerType]>) -> bool {
    allowed_triggers.is_none_or(|allowed| allowed.contains(&trigger_type))
}
