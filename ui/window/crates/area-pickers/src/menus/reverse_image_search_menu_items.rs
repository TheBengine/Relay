// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/ReverseImageSearchMenuItems.tsx

// Searching for the picture is left out: every picture here comes from the window's own address, which no
// search engine can open, and the source leaves the items out for those.

use base::tr;
use ui::action_menu::context_menu_icons::{CopyLinkIcon, OpenMediaLinkIcon};
use ui::action_menu::{MenuGroup, MenuItem};
use ui::commands::{text_copy_commands, toast_commands};
use view::prelude::*;

pub fn copy_url(url: Str, on_close: Callback) {
    view::spawn(async move {
        text_copy_commands::copy(&url, true).await;
        toast_commands::brief_success(tr!("Link copied to clipboard"));
        on_close.run();
    });
}

#[component]
pub fn CopyAndOpenMenuItems(image_url: Str, on_close: Callback, copy_label: Str, open_label: Str) -> Node {
    let copy = with!((image_url, on_close) move || copy_url(image_url.clone(), on_close.clone()));
    let open = move || {
        markdown::open_external_url(&image_url);
        on_close.run();
    };
    jsx! {
        <MenuGroup>
            <MenuItem icon={jsx! { <CopyLinkIcon size={20} /> }} onClick={copy}
                data-flx="ui.action-menu.items.reverse-image-search-menu-items.menu-item.copy">{copy_label}</MenuItem>
            <MenuItem icon={jsx! { <OpenMediaLinkIcon size={20} /> }} onClick={open}
                data-flx="ui.action-menu.items.reverse-image-search-menu-items.menu-item.open">{open_label}</MenuItem>
        </MenuGroup>
    }
}
