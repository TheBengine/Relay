// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/AddGuildButton.tsx

use super::guild_list_action_button::GuildListActionButton;
use crate::awaiting::rail_items::{
    combo_of_action, open_add_guild, open_context_menu_from_event, single_community_enabled, AddGuildView, MenuGroup,
    MenuItem,
};
use base::tr;
use css::GuildListActionButton as styles;
use icons::{HouseIcon, LinkIcon, PlusIcon};
use ui::keybind_hint::TooltipWithKeybind;
use view::prelude::*;

fn context_menu(on_close: Callback) -> Node {
    let choose = |view: AddGuildView| {
        with!((on_close) move || {
            open_add_guild(Some(view));
            on_close.run();
        })
    };
    jsx! {
        <MenuGroup data-flx="app.sidebar-nav.add-guild-button.handle-context-menu.menu-group">
            <MenuItem
                icon={jsx! {
                    <HouseIcon className={styles::menuIcon} data-flx="app.sidebar-nav.add-guild-button.handle-context-menu.menu-icon" />
                }}
                onClick={choose(AddGuildView::Create)}
                data-flx="app.sidebar-nav.add-guild-button.handle-context-menu.menu-item.add-guild"
            >
                {tr!("Create community")}
            </MenuItem>
            <MenuItem
                icon={jsx! {
                    <LinkIcon className={styles::menuIcon} weight="bold"
                        data-flx="app.sidebar-nav.add-guild-button.handle-context-menu.menu-icon--2" />
                }}
                onClick={choose(AddGuildView::Join)}
                data-flx="app.sidebar-nav.add-guild-button.handle-context-menu.menu-item.add-guild--2"
            >
                {tr!("Join community")}
            </MenuItem>
        </MenuGroup>
    }
}

#[component]
pub fn AddGuildButton() -> Node {
    if single_community_enabled() {
        return Node::Empty;
    }
    let button_label = tr!("Create or join a community");
    let label = button_label.clone();
    jsx! {
        <GuildListActionButton
            label={button_label}
            tooltip={move |()| jsx! { <TooltipWithKeybind label={&label} combo={combo_of_action("nav_add_guild")} /> }}
            icon={jsx! {
                <PlusIcon weight="bold" className={styles::iconText} data-flx="app.sidebar-nav.add-guild-button.icon-text" />
            }}
            onClick={|| open_add_guild(None)}
            onContextMenu={|e: MouseEvent| {
                e.prevent_default();
                e.stop_propagation();
                open_context_menu_from_event(&e, context_menu);
            }}
            hasDialogPopup={true}
            buttonDataFlx="app.sidebar-nav.add-guild-button.button.add-guild"
            dataFlx="app.sidebar-nav.add-guild-button"
        />
    }
}
