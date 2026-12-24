// SPDX-License-Identifier: AGPL-3.0-or-later

//! The quick CSS editor: a panel over the window, or a window of its own.

mod app_highlights;
pub mod code;
mod color_format;
mod color_swatch_picker;
mod discard;
mod editor;
mod editor_look;
mod editor_settings;
mod element_picker;
mod files;
mod format;
mod format_print;
mod host;
mod outline;
mod outline_list;
mod panel;
mod panel_layout;
mod preferences;
mod reference;
mod selectors;
mod shortcuts_modal;
mod specificity;
mod state_cache;
mod status_bar;
mod theme_file;
mod variable_info;
mod workspace;

pub use host::QuickCssEditorHost;

#[cfg(test)]
mod random_texts;
