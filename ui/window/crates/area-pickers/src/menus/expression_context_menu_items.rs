// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/ExpressionContextMenuItems.tsx

use super::clone_expression_menu_item::CloneExpressionMenuItem;
use super::expression_menu_config::ExpressionItem;
use super::reverse_image_search_menu_items::{copy_url, CopyAndOpenMenuItems};
use base::{tr, Id};
use css::MenuItems as styles;
use icons::{ClipboardIcon, StarIcon, Weight};
use ui::action_menu::{MenuGroup, MenuItem, SubMenu};
use ui::commands::text_copy_commands;
use view::prelude::*;

fn copy_id(id: Id, on_close: &Callback) {
    view::spawn(async move {
        text_copy_commands::copy(&id.to_string(), false).await;
    });
    on_close.run();
}

#[component]
pub fn ExpressionContextMenuItems(item: ExpressionItem, on_close: Callback) -> Node {
    let id = item.id();
    let can_favorite = item.can_favorite();
    let is_favorite = can_favorite && item.is_favorite();
    let star = jsx! {
        <StarIcon className={styles::iconSmall} weight={if is_favorite { Weight::Fill } else { Weight::Bold }}
            data-flx="ui.action-menu.items.expression-context-menu-items.icon-small" />
    };
    let clipboard = jsx! {
        <ClipboardIcon className={styles::iconSmall} data-flx="ui.action-menu.items.expression-context-menu-items.icon-small--2" />
    };
    jsx! {
        <>
            {(can_favorite || id.is_some()).then(|| jsx! {
                <MenuGroup>
                    {can_favorite.then(|| jsx! {
                        <MenuItem icon={star} onClick={with!((item) move || item.toggle_favorite())}
                            data-flx="ui.action-menu.items.expression-context-menu-items.menu-item.toggle-favorite">
                            {if is_favorite { item.unfavorite_label() } else { item.favorite_label() }}
                        </MenuItem>
                    })}
                    {id.map(|id| jsx! {
                        <MenuItem icon={clipboard} onClick={with!((on_close) move || copy_id(id, &on_close))}
                            data-flx="ui.action-menu.items.expression-context-menu-items.menu-item.copy-id">
                            {item.copy_id_label()}
                        </MenuItem>
                    })}
                </MenuGroup>
            })}
            {id.is_some().then(|| jsx! { <CloneExpressionMenuItem item={item.clone()} onClose={on_close.clone()} /> })}
            {item.url().map(|url| jsx! {
                <CopyAndOpenMenuItems imageUrl={url} onClose={on_close.clone()} copyLabel={item.copy_url_label()}
                    openLabel={item.open_label()} />
            })}
        </>
    }
}

#[component]
pub fn ExpressionInlineMenuItems(item: ExpressionItem, on_close: Callback) -> Node {
    let id = item.id();
    let url = item.url();
    let can_favorite = item.can_favorite();
    if !can_favorite && id.is_none() && url.is_none() {
        return Node::Empty;
    }
    let is_favorite = can_favorite && item.is_favorite();
    let more = with!((item, on_close) move || jsx! {
        <>
            {id.map(|id| jsx! {
                <MenuGroup>
                    <MenuItem icon={jsx! {
                            <ClipboardIcon className={styles::iconSmall}
                                data-flx="ui.action-menu.items.expression-context-menu-items.emoji-inline-menu-items.icon-small" />
                        }}
                        onClick={with!((on_close) move || copy_id(id, &on_close))}
                        data-flx="ui.action-menu.items.expression-context-menu-items.emoji-inline-menu-items.menu-item.copy-id">
                        {item.copy_id_label()}
                    </MenuItem>
                </MenuGroup>
            })}
            {id.is_some().then(|| jsx! { <CloneExpressionMenuItem item={item.clone()} onClose={on_close.clone()} /> })}
        </>
    });
    jsx! {
        <MenuGroup>
            {can_favorite.then(|| jsx! {
                <MenuItem onClick={with!((item) move || item.toggle_favorite())}
                    data-flx="ui.action-menu.items.expression-context-menu-items.emoji-inline-menu-items.menu-item.toggle-favorite">
                    {if is_favorite { item.unfavorite_label() } else { item.favorite_label() }}
                </MenuItem>
            })}
            {url.clone().map(|url| jsx! {
                <MenuItem onClick={with!((on_close) move || copy_url(url.clone(), on_close.clone()))}
                    data-flx="ui.action-menu.items.expression-context-menu-items.emoji-inline-menu-items.menu-item.copy-url">
                    {tr!("Copy image link")}
                </MenuItem>
            })}
            {url.clone().map(|url| jsx! {
                <MenuItem
                    onClick={with!((on_close) move || {
                        markdown::open_external_url(&url);
                        on_close.run();
                    })}
                    data-flx="ui.action-menu.items.expression-context-menu-items.emoji-inline-menu-items.menu-item.open-in-browser">
                    {tr!("Open image link")}
                </MenuItem>
            })}
            {(id.is_some() || url.is_some()).then(|| jsx! {
                <SubMenu label={item.more_label()} render={more}
                    data-flx="ui.action-menu.items.expression-context-menu-items.emoji-inline-menu-items.menu-item-submenu" />
            })}
        </MenuGroup>
    }
}
