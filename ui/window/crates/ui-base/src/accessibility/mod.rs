// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the user set about motion, text size and the like, and what helps those who use the keyboard or a screen reader.

mod accessibility_commands;
mod accessibility_settings;
mod accessibility_storage;
pub mod accessibility_store;
mod focusable_elements;
mod jump_sections;
mod keyboard_context_menu;
mod keyboard_mode_listener;
mod message_group_spacing;
mod motion_preferences_machine;
mod screen_reader;

pub use accessibility_commands::*;
pub use accessibility_settings::{
    AccessibilityPatch, AccessibilitySettings, ChannelTypingIndicatorMode, DmMessagePreviewMode, HdrDisplayMode,
};
pub use accessibility_storage::{
    normalize_custom_theme_css, read_custom_theme_css, CUSTOM_THEME_KEY, CUSTOM_THEME_SYNC_KEY, ZOOM_LEVEL_MAX, ZOOM_LEVEL_MIN,
};
pub use accessibility_store::{accessibility, Accessibility};
pub use focusable_elements::{
    find_tabbable_outside, focus_without_scrolling, is_focusable, is_hidden_from_user, is_tabbable, tabbable_elements, FOCUSABLE_SELECTOR,
};
pub use jump_sections::*;
pub use keyboard_context_menu::open_context_menu_for_focused_element;
pub use keyboard_mode_listener::{is_auth_path, use_keyboard_mode_listener};
pub use message_group_spacing::*;
pub use motion_preferences_machine::*;
pub use screen_reader::*;
