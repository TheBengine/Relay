// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/commands/FavoritesCommands.tsx

use crate::slots::{self, ConfirmHideFavorites};
use base::tr;
use std::rc::Rc;
use ui_base::accessibility::{accessibility, AccessibilityPatch};

pub fn confirm_hide_favorites(on_confirm: Option<Rc<dyn Fn()>>) {
    let path = [tr!("User settings"), tr!("Advanced"), tr!("Appearance"), tr!("Enable favourites")];
    slots::CONFIRM_HIDE_FAVORITES.call(ConfirmHideFavorites {
        settings_path: path.join(" > ").into(),
        on_primary: Rc::new(move || {
            accessibility().update_settings(AccessibilityPatch { show_favorites: Some(false), ..Default::default() });
            if let Some(on_confirm) = &on_confirm {
                on_confirm();
            }
        }),
    });
}
