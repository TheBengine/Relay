// SPDX-License-Identifier: AGPL-3.0-or-later

//! Controls: buttons, forms, menus, windows, avatars, and everything of `ui-base`.
//! Folders are those of the source: `features/ui/x` is `x`; `app/components/dialogs` is `dialogs`.

pub mod accordion;
pub mod action_menu;
pub mod alt_text_tooltip;
pub mod button;
pub mod character_counter;
pub mod checkbox;
/// `ui/components/form/ColorPickerField` and `app/components/floating/ColorPickerPopover`.
pub mod color_picker;
/// `ui/components/form/FormCombobox`.
pub mod combobox;
pub mod commands;
pub mod components;
pub mod constants;
pub mod dialogs;
pub mod emoji_tooltip;
pub mod floating_pane;
pub mod hooks_shared;
pub mod i18n;
pub mod icons;
pub mod info_alert;
pub mod keybind_hint;
mod mirrored_layers;
pub mod nagbar;
pub mod radio_group;
pub mod relay_dialogs;
pub mod resizable_pane;
pub mod searchable_list_popout;
pub mod segmented_tabs;
pub mod state;
pub mod stepped_carousel;
pub mod tabs;
pub mod timeline_list;
pub mod toast;
pub mod unread_indicators;
pub mod warning_alert;

pub use button::{Button, ButtonVariant};
pub use i18n::Trans;
pub use mirrored_layers::register as register_mirrored_layers;
pub use ui_base::focus_ring::FocusRing;
pub use ui_base::scroller::{ScrollAxis, ScrollOverflow, Scroller};
pub use ui_base::tooltip::{Tooltip, TooltipMaxWidth, TooltipPosition};
pub use ui_base::{accessibility, dnd, floating, hooks, motion, focus_ring, overlay, popover, scroller, theme, tooltip, virtual_list};

pub mod utils;
