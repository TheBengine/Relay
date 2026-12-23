// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/PersonalNotesContextMenu.tsx

use base::tr;
use ui::action_menu::context_menu_icons::DeleteIcon;
use ui::action_menu::{MenuGroup, MenuItem};
use ui::Trans;
use view::prelude::*;

#[component]
pub fn PersonalNotesContextMenu(on_purge: Callback, on_close: Callback<()>) -> Node {
    jsx! {
        <MenuGroup data-flx="ui.action-menu.personal-notes-context-menu.menu-group">
            <MenuItem
                icon={jsx! { <DeleteIcon size={16} data-flx="ui.action-menu.personal-notes-context-menu.delete-icon" /> }}
                danger={true}
                onClick={move || {
                    on_close.call(());
                    on_purge.call(());
                }}
                data-flx="ui.action-menu.personal-notes-context-menu.menu-item.close"
            >
                <Trans>{tr!("Purge personal notes")}</Trans>
            </MenuItem>
        </MenuGroup>
    }
}
