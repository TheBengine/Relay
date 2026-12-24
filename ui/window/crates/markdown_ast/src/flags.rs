// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/markdown/MarkdownParserFlags.ts

use fluxer_markdown_parser::ParserFlags;

/// Where a text is shown; decides what it may contain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MarkdownContext {
    StandardWithJumbo,
    RestrictedInlineReply,
    RestrictedUserBio,
    RestrictedEmbedDescription,
    #[default]
    StandardWithoutJumbo,
    RestrictedInlinePreview,
}

impl MarkdownContext {
    /// `isRestrictedInlineContext`: everything on one line.
    pub fn is_inline(self) -> bool {
        matches!(self, Self::RestrictedInlineReply | Self::RestrictedInlinePreview)
    }

    /// The source's number for it; part of every key.
    pub fn number(self) -> u8 {
        self as u8
    }
}

const STANDARD: u32 = ParserFlags::ALL;
const INLINE_REPLY: u32 = STANDARD
    & !(ParserFlags::ALLOW_BLOCKQUOTES
        | ParserFlags::ALLOW_MULTILINE_BLOCKQUOTES
        | ParserFlags::ALLOW_TABLES
        | ParserFlags::ALLOW_ALERTS
        | ParserFlags::ALLOW_HEADINGS
        | ParserFlags::ALLOW_LISTS);
const INLINE_PREVIEW: u32 = INLINE_REPLY | ParserFlags::ALLOW_HEADINGS | ParserFlags::ALLOW_LISTS;
const USER_BIO: u32 = STANDARD
    & !(ParserFlags::ALLOW_HEADINGS
        | ParserFlags::ALLOW_CODE_BLOCKS
        | ParserFlags::ALLOW_ROLE_MENTIONS
        | ParserFlags::ALLOW_EVERYONE_MENTIONS
        | ParserFlags::ALLOW_SUBTEXT
        | ParserFlags::ALLOW_TABLES
        | ParserFlags::ALLOW_ALERTS);

pub fn flags_for(context: MarkdownContext) -> u32 {
    match context {
        MarkdownContext::RestrictedInlineReply => INLINE_REPLY,
        MarkdownContext::RestrictedInlinePreview => INLINE_PREVIEW,
        MarkdownContext::RestrictedUserBio => USER_BIO,
        MarkdownContext::RestrictedEmbedDescription => STANDARD & !ParserFlags::ALLOW_TABLES,
        MarkdownContext::StandardWithJumbo | MarkdownContext::StandardWithoutJumbo => STANDARD,
    }
}
