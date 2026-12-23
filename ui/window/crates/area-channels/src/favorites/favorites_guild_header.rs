// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/FavoritesGuildHeader.tsx and floating/FavoritesGuildHeaderPopout.tsx

use super::favorites_menus::FavoritesGuildContextMenu;
use super::{add_favorite_channel_modal, favorite_name_modals};
use crate::guild::guild_header_popout::{GuildHeaderPopoutCheckboxItem, GuildHeaderPopoutItem};
use crate::layout::guild_header::GuildHeaderShell;
use base::tr;
use css::{FavoritesGuildHeader as styles, GuildHeader as header, GuildHeaderPopout as popout};
use icons::{CaretDownIcon, FolderPlusIcon, PlusCircleIcon, StarIcon};
use state::messaging::favorites::favorites;
use ui::commands::context_menu_commands;
use ui_base::hooks::{use_roving_focus_list, RovingFocus};
use ui_base::popover::PopoutRender;
use ui_base::state::popouts;
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[component]
fn FavoritesGuildHeaderPopout() -> Node {
    let list = use_roving_focus_list(RovingFocus::new(r#"[data-roving-focus="true"]"#));
    jsx! {
        <div className={popout::container} ref={list} role="menu" aria-orientation="vertical" tabIndex={-1} data-autofocus
            data-flx="app.floating.favorites-guild-header-popout.container">
            <GuildHeaderPopoutItem icon={PlusCircleIcon::ICON} title={tr!("Add channel")} onClick={|| add_favorite_channel_modal::open(None)} />
            <GuildHeaderPopoutItem icon={FolderPlusIcon::ICON} title={tr!("Create category")} onClick={favorite_name_modals::open_create_category} />
            <GuildHeaderPopoutCheckboxItem title={tr!("Hide muted channels")} checked={favorites().hide_muted_channels()}
                onChange={|hides| favorites().set_hide_muted_channels(hides)} />
        </div>
    }
}

#[component]
pub fn FavoritesGuildHeader() -> Node {
    let is_open = use_computed((), || popouts().is_open("favorites-guild-header"));
    let open_menu = use_callback((), |event: MouseEvent| {
        let menu = |on_close: Callback| jsx! { <FavoritesGuildContextMenu onClose={on_close} /> };
        context_menu_commands::open_from_event(&event, menu, Default::default());
    });
    let render = use_callback((), |_: PopoutRender| jsx! { <FavoritesGuildHeaderPopout /> });
    jsx! {
        <div className={cx![header::headerContainer, header::headerContainerNoBanner, (is_open, header::headerContainerActive)]}
            style={style! { "height" => rem_from_px(56.0) }} data-flx="app.favorites-guild-header.div">
            <GuildHeaderShell popoutId="favorites-guild-header" render={render} onContextMenu={open_menu} className={header::headerContent}
                ariaLabel={tr!("Open favourites menu")}>
                <div className={styles::headerIconContainer} data-flx="app.favorites-guild-header.header-icon-container">
                    <StarIcon weight="fill" className={cx![header::verifiedIconDefault, styles::headerIcon]}
                        data-flx="app.favorites-guild-header.header-icon" />
                    <span className={header::guildNameDefault} data-flx="app.favorites-guild-header.span">{tr!("Favourites")}</span>
                </div>
                <CaretDownIcon weight="bold" className={cx![header::caretIconDefault, (is_open, header::caretIconOpen)]}
                    data-flx="app.favorites-guild-header.caret-down-icon" />
            </GuildHeaderShell>
        </div>
    }
}
