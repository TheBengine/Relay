// SPDX-License-Identifier: AGPL-3.0-or-later
// After @base-ui/react/context-menu and the parts of floating-ui it stands on

//! What a menu does, whatever it looks like: `ContextMenu.Root`, `Portal`,
//! `Positioner`, `Popup`, the items and submenus of Base UI, with the same
//! elements, attributes, keys and delays. The menus of the window are in the
//! folder above.
//!
//! A [`Menu`] is one open list. A submenu knows its parent; events travel
//! from it to the parent as in React, because a portal keeps its place in the
//! tree of components.

mod focus;
mod hover;
mod items;
mod keys;
mod mark_others;
mod outside_press;
mod parts;
mod placing;
mod state;
mod submenu;

pub use items::{CheckboxItem, CheckboxItemIndicator, Group, GroupLabel, Item, RadioGroup, RadioItem, Separator};
pub use parts::{Backdrop, Popup, Portal, Positioner, Root};
pub use placing::{Rect, Sides};
pub use state::{Menu, MenuRef};
pub use submenu::{SubmenuRoot, SubmenuTrigger};
