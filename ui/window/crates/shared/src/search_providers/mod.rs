// SPDX-License-Identifier: AGPL-3.0-or-later

//! Searching the web for a text or a picture and translating a text: the lines of a menu, the question which page to
//! use, and what stands about it in the advanced settings.

mod add_custom_search_engine_modal;
mod menu_items;
mod search_engines_tab;
mod search_provider_picker_modal;

pub use menu_items::{ReverseImageSearchMenuItems, TranslateSelectionMenuItems, WebSearchMenuItems};
pub use search_engines_tab::SearchProvidersContent;
