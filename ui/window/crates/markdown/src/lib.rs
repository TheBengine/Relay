// SPDX-License-Identifier: AGPL-3.0-or-later

//! Message text: from what was written to what is shown, copied and read aloud.

pub mod highlight;
pub mod lookup;
mod external_url;
mod tick;
pub mod render;
mod stores;
pub mod text;

pub mod guild_acronym;
pub use markdown_ast::MarkdownContext;
pub use render::{MarkdownOptions, SafeMarkdown};
pub use external_url::open_external_url;
pub use stores::start;
