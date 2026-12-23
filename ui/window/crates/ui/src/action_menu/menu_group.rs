// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/MenuGroup.tsx

use super::context_menu::{items_of, MenuGroupPrimitive, MenuSeparator};
use view::prelude::*;

/// Items that belong together, with a line after them. Without any there is nothing.
#[component]
pub fn MenuGroup(children: Node) -> Node {
    jsx! {
        <>
            {items_of(&children).map(|items| jsx! {
                <>
                    <MenuGroupPrimitive>{items}</MenuGroupPrimitive>
                    <MenuSeparator />
                </>
            })}
        </>
    }
}
