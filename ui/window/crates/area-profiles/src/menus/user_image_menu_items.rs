// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/UserImageMenuItems.tsx and ReverseImageSearchMenuItems.tsx

//! Pictures in Relay come from an address on this PC, which no search engine can open: copying and opening is what is left.

use base::tr;
use state::user::profile_display_utils::{self, ProfileDisplayContext, ProfilePreviewOverrides};
use ui::action_menu::context_menu_icons::{CopyLinkIcon, OpenMediaLinkIcon};
use ui::action_menu::{MenuGroup, MenuItem};
use ui::commands::{text_copy_commands, toast_commands};
use view::prelude::*;

pub fn get_user_menu_avatar_url(context: &ProfileDisplayContext, overrides: &ProfilePreviewOverrides) -> Option<Str> {
    profile_display_utils::get_profile_avatar_menu_url(context, overrides)
}

pub fn get_user_menu_banner_url(context: &ProfileDisplayContext, overrides: &ProfilePreviewOverrides) -> Option<Str> {
    profile_display_utils::get_profile_banner_url(context, overrides, true, None)
}

#[component]
fn PictureLinkMenuItems(image_url: Str, copy_label: Str, open_label: Str, on_close: Callback) -> Node {
    let copy_icon = jsx! { <CopyLinkIcon size={20} data-flx="ui.action-menu.items.reverse-image-search-menu-items.copy-link-icon" /> };
    let open_icon = jsx! { <OpenMediaLinkIcon size={20} data-flx="ui.action-menu.items.reverse-image-search-menu-items.open-media-link-icon" /> };
    let copy = with!((image_url, on_close) move || {
        view::spawn(with!((image_url, on_close) async move {
            text_copy_commands::copy(&image_url, true).await;
            toast_commands::brief_success(tr!("Link copied to clipboard"));
            on_close.run();
        }));
    });
    let open = move || {
        markdown::open_external_url(&image_url);
        on_close.run();
    };
    jsx! {
        <MenuGroup>
            <MenuItem icon={copy_icon} onClick={copy}>{copy_label}</MenuItem>
            <MenuItem icon={open_icon} onClick={open}>{open_label}</MenuItem>
        </MenuGroup>
    }
}

/// The addresses as `get_user_menu_avatar_url` and `get_user_menu_banner_url` answer them.
#[component]
pub fn UserImageMenuItems(avatar_url: Option<Str>, banner_url: Option<Str>, on_close: Callback) -> Node {
    jsx! {
        <>
            {avatar_url.map(|url| jsx! {
                <PictureLinkMenuItems imageUrl={url} copyLabel={tr!("Copy avatar URL")} openLabel={tr!("Open avatar in browser")} onClose={&on_close} />
            })}
            {banner_url.map(|url| jsx! {
                <PictureLinkMenuItems imageUrl={url} copyLabel={tr!("Copy banner URL")} openLabel={tr!("Open banner in browser")} onClose={&on_close} />
            })}
        </>
    }
}
