// SPDX-License-Identifier: AGPL-3.0-or-later

//! Message text: from what was written to what is shown, copied and read aloud.

pub mod highlight;
pub mod lookup;
pub mod guild_acronym;
mod pending;
pub mod render;
mod stores;
pub mod text;

pub use markdown_ast::MarkdownContext;
pub use render::{MarkdownOptions, SafeMarkdown};
pub use stores::start;
