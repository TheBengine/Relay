// SPDX-License-Identifier: AGPL-3.0-or-later

//! Menus: `context_menu` has what they are made of, `data_menu_renderer` shows
//! those that are written as a table, `menu` does the keys, the pointer and the places.

pub mod context_menu;
pub mod context_menu_icons;
pub mod data_menu_renderer;
pub mod items;
pub mod menu;
pub mod menu_group;
pub mod menu_groups;
pub mod menu_item;
pub mod menu_item_radio;
pub mod menu_item_slider;
pub mod overlay_context_menu;
pub mod use_context_menu_trigger;

pub use context_menu::{
    use_context_menu_close, CheckboxItem, ContextMenu, MenuGroupLabel, MenuItemPrimitive, MenuSeparator, SubMenu,
};
pub use data_menu_renderer::{data_menu_items, menu_group, DataMenuRenderer, MenuData, MenuEntry};
pub use menu_group::MenuGroup;
pub use menu_groups::MenuGroups;
pub use menu_item::MenuItem;
pub use menu_item_radio::MenuItemRadio;
pub use menu_item_slider::MenuItemSlider;
pub use use_context_menu_trigger::{use_context_menu_trigger, ContextMenuTrigger};
