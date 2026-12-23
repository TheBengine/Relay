// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/GroupMatureContentSwitch.tsx

use base::{texts, tr};
use ui::components::form::Switch;
use view::prelude::*;

#[component]
pub fn GroupMatureContentSwitch(value: bool, on_change: Callback<bool>, #[rest] rest: Attrs) -> Node {
    jsx! {
        <Switch
            label={tr!(texts::MATURE_CONTENT)}
            description={tr!("Allows media flagged as sensitive in this group. Everyone in the group must be 18 or older. Each member still sees it according to their own sensitive content settings.")}
            value={value}
            onChange={on_change}
            {..rest}
        />
    }
}
