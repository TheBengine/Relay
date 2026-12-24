// SPDX-License-Identifier: AGPL-3.0-or-later

//! The text field of the composer: what Lexical is to the TypeScript window.
//!
//! `core` is Lexical, carried over as far as the window uses it (MIT, Meta
//! Platforms); `composer` and `search` are Fluxer's two fields made of it.

pub mod composer;
pub mod core;
pub mod lexical_undo_redo_registry;
pub mod search;
