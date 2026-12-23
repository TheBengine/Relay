// SPDX-License-Identifier: AGPL-3.0-or-later

//! What is worked out of a text without drawing it.

pub mod ansi;
pub mod dates;
pub mod jumbo;
pub mod media_urls;
pub mod message_copy_text;
pub mod parse_cache;
pub mod plaintext;
pub mod refs;

pub use ansi::convert_ansi_to_html;
pub use dates::format_timestamp;
pub(crate) use dates::{date_from_unix_seconds, date_time_with_seconds, relative_to_now};
pub(crate) use jumbo::{exceeds_emoji_count, should_render_as_jumbo_emojis};
pub use parse_cache::parse_markdown_content;
pub(crate) use plaintext::command_name;
pub use plaintext::{normalise_url_for_comparison, render_table_node_to_markdown, PlaintextOptions};
