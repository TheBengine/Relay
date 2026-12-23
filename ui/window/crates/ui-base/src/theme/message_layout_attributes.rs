// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/layout/MessageLayoutAttributes.ts

//! The rules for these attributes, and the sizes of `MessageLayoutSpec.ts`, are in the present window's own style
//! file (`styles/generated/message-layout.css`), which this window loads too.
//! `<div {..compact_markdown_props()}>` in a compact message.

use view::Attrs;

pub const COMPACT_MARKDOWN_ATTRIBUTE: &str = "data-compact-markdown";
pub const COMPACT_MESSAGE_PREFIX_ATTRIBUTE: &str = "data-compact-message-prefix";

pub fn compact_markdown_props() -> Attrs {
    Attrs::new().set(COMPACT_MARKDOWN_ATTRIBUTE, "true")
}
pub fn compact_message_prefix_props() -> Attrs {
    Attrs::new().set(COMPACT_MESSAGE_PREFIX_ATTRIBUTE, "true")
}
