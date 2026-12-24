// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/MediaContextMenu.tsx and items/MediaMenuData.tsx

use super::edit_alt_text_modal::{can_edit_alt_text, EditAltTextModal};
use super::media_clipboard::{copy_media_link_to_clipboard, copy_media_to_clipboard, show_media_expired};
use crate::messaging::file_download_utils::{download, is_media_download_hidden, is_relay_media_url};
use crate::messaging::media_viewer_item_utils::MediaKind;
use crate::place::MediaPlace;
use base::{tr, Str};
use state::expressions::favorite_gif_commands::{add_favorite_gif_from_media, remove_favorite_gif_by_url, FavoriteGifFromMediaParams};
use state::messaging::media_proxy_utils::strip_media_proxy_params;
use shared::search_providers::ReverseImageSearchMenuItems;
use state::slots::{MediaFavorite, MessageMenu, MEDIA_IS_FAVORITE, MESSAGE_MENU, TOGGLE_MEDIA_FAVORITE};
use state::{Channel, Message};
use std::rc::Rc;
use ui::action_menu::context_menu_icons::FavoriteIcon;
use ui::action_menu::{MenuGroup, MenuItem};
use icons::PencilSimpleIcon;
use ui::commands::context_menu_commands::open_from_event;
use ui::commands::modal_commands;
use ui_base::theme::rem_from_px::rem_from_px;
use view::prelude::*;

/// About what the menu of the right mouse button is.
#[derive(Clone, Default, PartialEq)]
pub struct MediaMenu {
    pub place: MediaPlace,
    pub source_channel: Option<Rc<Channel>>,
    pub original_src: Str,
    pub proxy_url: Str,
    pub kind: MediaKind,
    pub default_name: Str,
    pub default_alt_text: Option<Str>,
    pub natural_width: f64,
    pub natural_height: f64,
    pub hide_reply: bool,
}

struct Labels {
    copy: Str,
    download: Str,
    copy_link: Str,
    open_link: Str,
}

fn labels(kind: MediaKind) -> Labels {
    let [copy, download, copy_link, open_link] = match kind {
        MediaKind::Image => [tr!("Copy image"), tr!("Download image"), tr!("Copy image link"), tr!("Open image link")],
        MediaKind::Gif | MediaKind::Gifv => [tr!("Copy GIF"), tr!("Download GIF"), tr!("Copy GIF link"), tr!("Open GIF link")],
        MediaKind::Video => [tr!("Copy video"), tr!("Download video"), tr!("Copy video link"), tr!("Open video link")],
        MediaKind::Audio => [tr!("Copy audio"), tr!("Download audio"), tr!("Copy audio link"), tr!("Open audio link")],
        MediaKind::File => [tr!("Copy link"), tr!("Download file"), tr!("Copy file link"), tr!("Open file link")],
    };
    Labels { copy, download, copy_link, open_link }
}

impl MediaMenu {
    fn favorite(&self) -> MediaFavorite {
        MediaFavorite {
            channel_id: self.place.channel_id(),
            message_id: self.place.message_id(),
            attachment_id: self.place.attachment_id,
            embed_index: self.place.embed_index,
            default_name: self.default_name.clone(),
            default_alt_text: self.default_alt_text.clone(),
            content_hash: self.place.content_hash.clone(),
            gif: None,
        }
    }
    fn download(&self) {
        if self.original_src.is_empty() {
            return show_media_expired();
        }
        let has_proxy = !self.proxy_url.is_empty();
        let src = if has_proxy { strip_media_proxy_params(&self.proxy_url) } else { self.original_src.clone() };
        download(src, self.kind, None);
    }
    fn toggle_gif(&self, is_favorite: bool) {
        if self.original_src.is_empty() {
            return;
        }
        if is_favorite {
            return remove_favorite_gif_by_url(&self.original_src);
        }
        let proxy_url = if self.proxy_url.is_empty() { &self.original_src } else { &self.proxy_url };
        add_favorite_gif_from_media(FavoriteGifFromMediaParams {
            url: self.original_src.clone(),
            proxy_url: Some(proxy_url.clone()),
            width: Some(self.natural_width as u32),
            height: Some(self.natural_height as u32),
            ..FavoriteGifFromMediaParams::default()
        });
    }
}

fn favorite_item(is_favorite: bool, add: Str, remove: Str, toggle: impl Fn() + 'static) -> Node {
    jsx! {
        <MenuItem icon={jsx! { <FavoriteIcon filled={is_favorite} size={20} /> }} onClick={toggle}>
            {if is_favorite { remove } else { add }}
        </MenuItem>
    }
}

/// The favorites, in the submenu "More media actions".
#[component]
fn FavoriteItems(menu: Rc<MediaMenu>) -> Node {
    let favorite = menu.favorite();
    let is_saved = MEDIA_IS_FAVORITE.is_filled() && MEDIA_IS_FAVORITE.call(favorite.clone());
    let toggle = move || TOGGLE_MEDIA_FAVORITE.call(favorite.clone());
    if !matches!(menu.kind, MediaKind::Gif | MediaKind::Gifv) {
        let saved = favorite_item(is_saved, tr!("Add to favourites"), tr!("Remove from favourites"), toggle);
        return jsx! { <MenuGroup>{saved}</MenuGroup> };
    }
    let has_url = state::favorite_gif().has_url(&menu.original_src);
    let (add, remove) = (tr!("Add to URL-only GIF favourites"), tr!("Remove from URL-only GIF favourites"));
    let known = favorite_item(has_url, add, remove, move || menu.toggle_gif(has_url));
    let saved = favorite_item(is_saved, tr!("Add to saved media"), tr!("Remove from saved media"), toggle);
    jsx! { <MenuGroup>{known}{saved}</MenuGroup> }
}

fn message_menu(menu: &Rc<MediaMenu>, message: Rc<Message>, on_close: Callback) -> Node {
    let labels = labels(menu.kind);
    let has_link = !is_relay_media_url(&menu.original_src);
    let hides_download = is_media_download_hidden(menu.place.channel_id(), menu.kind);
    // Of all but pictures it is the address that is copied.
    let offers_copy = has_link || menu.kind == MediaKind::Image;
    let menu = menu.clone();
    let save = with!((menu) move || menu.download());
    let copy = with!((menu) move || view::spawn(copy_media_to_clipboard(menu.original_src.clone(), menu.proxy_url.clone(), menu.kind)));
    let copy_link = with!((menu) move || view::spawn(copy_media_link_to_clipboard(menu.original_src.clone())));
    let open_link = with!((menu) move || if menu.original_src.is_empty() {
        show_media_expired();
    } else {
        markdown::open_external_url(&menu.original_src);
    });
    let is_picture = matches!(menu.kind, MediaKind::Image | MediaKind::Gif | MediaKind::Gifv);
    let searchable = is_picture.then(|| menu.original_src.clone());
    let search_close = on_close.clone();
    let place = &menu.place;
    let described = place.attachment_id.filter(|_| can_edit_alt_text(&message, place.attachment_id, place.snapshot_index));
    let edit_alt_text = described.map(|attachment_id| {
        let edit = with!((message, on_close) move || {
            let message = message.clone();
            on_close.call(());
            modal_commands::push(modal_commands::modal(move || {
                jsx! { <EditAltTextModal message={message.clone()} attachmentId={attachment_id} /> }
            }));
        });
        jsx! { <MenuGroup><MenuItem icon={jsx! { <PencilSimpleIcon size={rem_from_px(20)} /> }} onClick={edit}>{tr!("Edit alt text")}</MenuItem></MenuGroup> }
    });
    MESSAGE_MENU.call(MessageMenu {
        message,
        source_channel: menu.source_channel.clone(),
        on_delete: menu.place.on_delete.clone(),
        on_close,
        link_url: None,
        inline_media_items: (!hides_download).then(|| jsx! {
            <>
                {offers_copy.then(|| jsx! { <MenuItem onClick={copy}>{labels.copy}</MenuItem> })}
                <MenuItem onClick={save}>{labels.download}</MenuItem>
            </>
        }),
        inline_sticker_items: None,
        media_links: has_link.then(|| jsx! {
            <>
                <MenuItem onClick={copy_link}>{labels.copy_link}</MenuItem>
                <MenuItem onClick={open_link}>{labels.open_link}</MenuItem>
            </>
        }),
        media_submenu: Some(jsx! {
            <>
                <FavoriteItems menu={menu.clone()} />
                {edit_alt_text}
                {searchable.map(|url| jsx! { <ReverseImageSearchMenuItems imageUrl={url} onClose={search_close} /> })}
            </>
        }),
        hide_reply: menu.hide_reply,
    })
}

/// Opens it, unless the picture is only shown as a preview.
pub fn open_media_menu(event: &MouseEvent, menu: &MediaMenu) {
    let Some(message) = menu.place.message.clone().filter(|_| menu.place.has_menu() && MESSAGE_MENU.is_filled()) else {
        return;
    };
    event.prevent_default();
    event.stop_propagation();
    let menu = Rc::new(menu.clone());
    open_from_event(event, move |on_close: Callback| message_menu(&menu, message.clone(), on_close), Default::default());
}
