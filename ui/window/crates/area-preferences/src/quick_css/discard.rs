// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/QuickCssEditorDiscard.tsx

use crate::themes::commands::revert_quick_css_editor;
use crate::themes::settings_state::theme_settings;
use base::{texts, tr};
use shared::confirm_modal::ConfirmModal;
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::ButtonVariant;
use ui_base::overlay::portal_host::active_portal_host;
use ui_base::theme::{theme_library, ThemeLibraryTheme};
use view::prelude::*;

fn edited_theme() -> Option<Rc<ThemeLibraryTheme>> {
    theme_library().theme(&theme_settings().file())
}

pub fn confirm_discard_theme_changes(on_discard: impl Fn() + 'static) {
    let label = untracked(edited_theme).map(|theme| theme.label().clone()).unwrap_or_default();
    let on_discard = Rc::new(on_discard);
    let modal = move || {
        let discard = with!((on_discard) move |_| {
            if let Some(theme) = untracked(edited_theme) {
                revert_quick_css_editor(&theme.css);
            }
            on_discard();
            None
        });
        jsx! {
            <ConfirmModal title={tr!("Discard changes to {themeName}?", themeName = &label)}
                description={tr!("Your changes to this theme haven't been saved.")} primaryText={tr!("Discard")}
                primaryVariant={ButtonVariant::Danger} secondaryText={texts::CANCEL} onPrimary={discard} />
        }
    };
    match active_portal_host() {
        Some(host) => modal_commands::push_to_portal_host(modal, host),
        None => modal_commands::push(modal),
    }
}

/// Asks first when the open theme has changes that are not saved.
pub fn request_quick_css_editor_close(close: impl Fn() + 'static) {
    if theme_settings().dirty.get_untracked() {
        confirm_discard_theme_changes(close);
    } else {
        close();
    }
}
