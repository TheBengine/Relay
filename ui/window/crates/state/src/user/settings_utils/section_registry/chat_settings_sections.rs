// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/section_registry/ChatSettingsSections.ts
// Written by scripts/settings_tables.mjs. Do not edit.

use crate::user::settings_utils::settings_metadata::Section;

#[rustfmt::skip]
pub const ROWS: &[Section] = &[
    Section { id: "display", tab: "chat_settings", label: "Display", description: None, keywords: &["Reactions", "Emoji", "React", "Media display", "Inline media", "Embedded media", "Uploaded media", "Media", "Inline", "Images", "Videos", "Attachments", "Link previews", "Website previews", "Show embeds", "Embeds", "Previews", "Links", "URL preview", "Link preview", "Spoilers", "Spoiler", "Hide", "Reveal", "Moderator", "Mod", "Manage messages", "Channels I moderate"], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "input", tab: "chat_settings", label: "Input", description: None, keywords: &["Autocomplete", "Suggestions", "Emoji picker", "Mentions", "Sticker", "Stickers", "Expressions", "Colon", "Emoticons", "Smileys", "Text replacement", "Colon autocomplete", "Expression autocomplete", "Saved media autocomplete", "Media button", "Send button", "Scroll", "Scroll to bottom", "Sent messages", "Composer button", "Composer buttons", "Message input buttons", "Toolbar"], is_advanced: false, audience: None, tags: &["chat"], added_at: None, badges: &[], is_visible: None },
];
