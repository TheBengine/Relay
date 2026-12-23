// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/PasteSegmentUtils.ts and the lookups in useChannelComposerPaste.tsx

use base::Id;
use editor::composer::markdown_spans::{analyze_composer_markdown, DEFAULT_COMPOSER_MARKDOWN_FLAGS};
use editor::composer::parser::{EmojiKind, MentionKind, Node};
use editor::composer::textarea_segment_manager::{MentionSegment, MentionSegmentType};
use editor::core::wide::Wide;
use state::user::nickname_utils::format_user_tag_for_streamer_mode;
use state::{channels, emoji, guilds, users};

fn segment_for_pasted_token(node: &Node, guild_id: Option<Id>) -> Option<(String, MentionSegmentType, Id)> {
    match node {
        Node::Emoji { kind: EmojiKind::Custom { id, .. }, .. } => {
            let found = emoji().get_emoji_by_id(Id::parse(id)?)?;
            Some((format!(":{}:", found.name), MentionSegmentType::Emoji, found.id?))
        }
        Node::Mention { kind: MentionKind::User { id }, .. } => {
            let user = users().get_user(Id::parse(id)?)?;
            Some((format!("@{}", format_user_tag_for_streamer_mode(&user)), MentionSegmentType::User, user.id))
        }
        Node::Mention { kind: MentionKind::Channel { id }, .. } => {
            let channel = channels().get_channel(Id::parse(id)?)?;
            let name = channel.name.as_ref().filter(|name| !name.is_empty())?;
            Some((format!("#{name}"), MentionSegmentType::Channel, channel.id))
        }
        Node::Mention { kind: MentionKind::Role { id }, .. } => {
            let role = guilds().get_guild_role(guild_id?, Id::parse(id)?).filter(|role| Some(role.id) != guild_id)?;
            Some((format!("@{}", role.name), MentionSegmentType::Role, role.id))
        }
        _ => None,
    }
}

/// The mentions and emojis in a text from elsewhere, as chips.
pub fn detect_pasted_segments(pasted: &Wide, guild_id: Option<Id>) -> Vec<MentionSegment> {
    let analysis = analyze_composer_markdown(pasted, DEFAULT_COMPOSER_MARKDOWN_FLAGS);
    let segment = |token: &editor::composer::markdown_spans::MarkdownToken| {
        let (display_text, kind, id) = segment_for_pasted_token(&token.node, guild_id)?;
        Some(MentionSegment {
            kind,
            id: id.to_string().into(),
            display_text: display_text.into(),
            actual_text: pasted.slice(token.start, token.end),
            start: token.start,
            end: token.end,
        })
    };
    analysis.tokens.iter().filter_map(segment).collect()
}
