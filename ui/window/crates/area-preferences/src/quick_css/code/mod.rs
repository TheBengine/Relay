// SPDX-License-Identifier: AGPL-3.0-or-later

//! A code field for CSS, in place of CodeMirror: the text with its history (`buffer`), what stands
//! where in it (`tokens`, `tree`), what keys do (`commands`, `keys`) and the elements (`page`).

pub mod buffer;
pub mod commands;
mod completion_popup;
mod completions;
mod elements;
mod fuzzy;
mod keys;
pub mod lines;
pub mod lint;
mod mouse;
pub mod page;
mod panels;
mod phrases;
mod search;
mod snippets;
mod swatches;
pub mod tokens;
mod tooltips;
pub mod tree;
mod typing;
pub mod view;
mod words;
