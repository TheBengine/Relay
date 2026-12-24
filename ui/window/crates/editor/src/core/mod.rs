// SPDX-License-Identifier: AGPL-3.0-or-later

//! Lexical, as far as the window uses it.

pub mod caret;
mod collect;
pub mod commands;
pub mod delete;
mod composition;
pub mod dom;
pub(crate) mod dom_selection;
pub mod editor;
mod events;
pub mod field;
pub mod history;
mod input;
mod insert;
pub mod mouse;
mod mutations;
pub mod node;
mod normalize;
pub mod plain_text;
pub mod range;
mod reconciler;
pub mod scroll;
pub mod selection;
pub mod state;
mod text;
pub mod text_dom;
pub mod theme;
pub mod tree;
mod tree_select;
pub mod update;
pub mod wide;
