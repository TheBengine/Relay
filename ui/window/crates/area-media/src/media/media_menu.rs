// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/MediaContextMenu.tsx

use crate::messaging::media_viewer_item_utils::MediaKind;
use crate::place::MediaPlace;
use base::Str;
use state::Channel;
use std::rc::Rc;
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
}

/// Opens it, unless the picture is only shown as a preview.
pub fn open_media_menu(event: &MouseEvent, menu: &MediaMenu) {
    if !menu.place.has_menu() {
        return;
    }
    event.prevent_default();
    event.stop_propagation();
}
