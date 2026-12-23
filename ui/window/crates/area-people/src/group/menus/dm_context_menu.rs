// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/DMContextMenu.tsx

use super::dm_menu_data::use_dm_menu_data;
use super::dm_menu_items::MuteDMMenuItem;
use state::{Channel, User};
use std::rc::Rc;
use ui::action_menu::{DataMenuRenderer, MenuGroup};
use view::prelude::*;

#[component]
pub fn DMContextMenu(channel: Rc<Channel>, recipient: Option<Rc<User>>, on_close: Callback<()>) -> Node {
    let groups = use_dm_menu_data(&channel, recipient, &on_close);
    jsx! {
        <>
            <DataMenuRenderer groups={groups} />
            <MenuGroup><MuteDMMenuItem channel={channel} onClose={on_close} /></MenuGroup>
        </>
    }
}
