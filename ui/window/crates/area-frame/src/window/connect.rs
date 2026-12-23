// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the lower crates ask of the stores above them. The source imports those directly.

use super::window::window;
use crate::input::keyboard_mode_intro_modal::KeyboardModeIntroModal;
use crate::input::keyboard_shortcuts_cheatsheet_modal::KeyboardShortcutsCheatsheetModal;
use host::synced::{field, preferences::KeyboardModeIntroState, synced_field};
use std::rc::Rc;
use crate::alerts::external_link_warning_modal::ExternalLinkWarningModal;
use state::slots::{self, ErrorDialogIn};
use ui::commands::{context_menu_commands, modal_commands, text_copy_commands, toast_commands};
use ui::dialogs::alerts::{show_generic_error_modal, show_generic_error_modal_in_portal, FeatureTemporarilyDisabledModal};
use ui::state::context_menu::context_menu;
use ui::state::{above, keyboard_mode, modals, popouts, ToastProps, ToastType};
use ui_base::utils::input_focus::{connect_focus_blockers, FocusBlockers};
use view::prelude::*;

/// Before the stores start: whether something is read depends on it.
pub fn register() {
    slots::WINDOW_IS_FOCUSED.fill(|()| window().is_focused());
    slots::CLOSE_MENUS.fill(|()| {
        context_menu_commands::close();
        popouts().close_all();
    });
    slots::TOAST.fill(|toast: slots::Toast| {
        let kind = match toast.kind {
            "success" => ToastType::Success,
            "error" => ToastType::Error,
            _ => ToastType::Info,
        };
        toast_commands::create_toast(ToastProps::new(kind, toast.text));
    });
    slots::ERROR_DIALOG.fill(|error: slots::ErrorDialog| show_generic_error_modal(Some(error.title), error.message));
    slots::ERROR_DIALOG_IN.fill(|error: ErrorDialogIn| {
        show_generic_error_modal_in_portal(Some(error.title), error.message, error.portal_host);
    });
    slots::FEATURE_TEMPORARILY_DISABLED.fill(|()| modal_commands::push(|| jsx! { <FeatureTemporarilyDisabledModal /> }));
    slots::DOCUMENT_TITLE_PRODUCT_NAME.fill(|_| super::document_title::refresh_document_title());
<<<<<<< HEAD
=======
    slots::USE_DOCUMENT_TITLE.fill(super::document_title::use_document_title);
>>>>>>> b06e49ffec78cd89fa6d2527633cc1bd001f8425
    slots::POPOUT_IS_OPEN.fill(|key| popouts().is_open(key));
    slots::CLOSE_POPOUT.fill(|key| popouts().request_close(&key.into()));
    slots::COPY_TEXT.fill(|text| {
        view::spawn(async move {
            text_copy_commands::copy(&text, false).await;
        });
    });
    slots::WARN_OF_LINK.fill(|url| modal_commands::push(move || jsx! { <ExternalLinkWarningModal url={url.clone()} /> }));
<<<<<<< HEAD
    slots::USE_DOCUMENT_TITLE.fill(super::document_title::use_document_title);
=======
>>>>>>> b06e49ffec78cd89fa6d2527633cc1bd001f8425
    slots::KEYBOARD_SHORTCUTS_CHEATSHEET.fill(|()| jsx! { <KeyboardShortcutsCheatsheetModal /> });
}

/// Once the stores have their values.
pub fn connect() {
    above::set_context_menu_open(|document| context_menu().in_document(document).is_some());
    above::set_close_all_modals(|| modals().pop_all());
    ui_base::hooks::set_context_menu_target(|| {
        context_menu().current().and_then(|menu| menu.target).map(Into::into)
    });
    connect_focus_blockers(FocusBlockers {
        has_modal_open: Rc::new(modal_commands::has_modal_open),
        has_popouts_open: Rc::new(crate::awaiting::user_area::has_popouts_open),
        is_media_viewer_open: Rc::new(crate::awaiting::user_area::media_viewer_open),
        is_quick_switcher_open: Rc::new(crate::awaiting::user_area::quick_switcher_open),
    });
    keyboard_mode().on_show_intro(|| {
        let is_free = !modal_commands::has_modal_open();
        if is_free {
            modal_commands::push(|| jsx! { <KeyboardModeIntroModal /> });
        }
        is_free
    });
    synced_field(
        field::KEYBOARD_MODE_INTRO,
        keyboard_mode(),
        |mode| KeyboardModeIntroState { seen: mode.intro_seen(), ..Default::default() },
        |mode, message| mode.set_intro_seen(message.seen),
    )
    .start();
}
