// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/MenuGroups.tsx

use super::MenuGroup;
use view::prelude::*;

/// Shows the groups among its children only.
#[component]
pub fn MenuGroups(children: Node) -> Node {
    Node::fragment(children.to_vec().into_iter().filter(|child| child.is::<MenuGroup>()).collect())
}
