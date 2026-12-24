// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/MenuItem.tsx

use super::MenuItemPrimitive;
use view::prelude::*;

/// `onClick` runs when it is picked, with the mouse or a key; the menu closes after it.
#[component]
pub fn MenuItem(
    children: Node,
    icon: Node,
    danger: bool,
    disabled: bool,
    hint: Node,
    shortcut: Node,
    class_name: Option<Str>,
    #[default(true)] close_on_select: bool,
    #[rest] rest: Attrs,
) -> Node {
    jsx! {
        <MenuItemPrimitive label={Str::from(children.text())} className={class_name} disabled={disabled} danger={danger}
            icon={icon} closeOnSelect={close_on_select} hint={hint} shortcut={shortcut} {..rest}>
            {children}
        </MenuItemPrimitive>
    }
}
