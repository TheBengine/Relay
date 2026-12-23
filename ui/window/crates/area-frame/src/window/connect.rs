// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the lower crates ask of the stores above them. The source imports those directly.

use super::window::window;
use crate::input::keyboard_mode_intro_modal::KeyboardModeIntroModal;
use crate::input::keyboard_shortcuts_cheatsheet_modal::KeyboardShortcutsCheatsheetModal;
use base::wire;
use host::synced::{field, preferences::KeyboardModeIntroState, synced_field};
use std::rc::Rc;
use state::slots;
use ui::commands::{context_menu_commands, modal_commands, toast_commands};
use ui::dialogs::alerts::{show_generic_error_modal, FeatureTemporarilyDisabledModal};
use ui::state::context_menu::context_menu;
use ui::state::{above, keyboard_mode, modals, popouts, ToastProps, ToastType};
use ui_base::accessibility::{connect_user_settings, AnimatedMedia, AnimatedMediaPatch, StickerAnimation, UserSettingsLink};
use ui_base::theme::{account_theme, load_script_font, save_synced_theme_with};
use ui_base::utils::input_focus::{connect_focus_blockers, FocusBlockers};
use view::prelude::*;

fn save_settings(change: impl FnOnce(&mut wire::UserSettings)) {
    let mut settings = wire::UserSettings::default();
    change(&mut settings);
    view::spawn(async move { drop(state::user::user_settings_commands::update(settings).await) });
}

fn field_of<T>(value: Option<T>) -> wire::Field<T> {
    value.map_or(wire::Field::Absent, wire::Field::Is)
}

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
    slots::FEATURE_TEMPORARILY_DISABLED.fill(|()| modal_commands::push(|| jsx! { <FeatureTemporarilyDisabledModal /> }));
    slots::DOCUMENT_TITLE_PRODUCT_NAME.fill(|_| super::document_title::refresh_document_title());
    slots::LOAD_SCRIPT_FONT.fill(load_script_font);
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
    connect_user_settings(UserSettingsLink {
        animated_media: Callback::new(|()| {
            let settings = state::user_settings();
            AnimatedMedia {
                animate_emoji: settings.animate_emoji(),
                gif_auto_play: settings.gif_auto_play(),
                animate_stickers: StickerAnimation::from_number(settings.animate_stickers().into()).unwrap_or_default(),
            }
        }),
        update: Callback::new(|patch: AnimatedMediaPatch| save_settings(|settings| {
            settings.animate_emoji = field_of(patch.animate_emoji);
            settings.gif_auto_play = field_of(patch.gif_auto_play);
            settings.animate_stickers = field_of(patch.animate_stickers.map(|value| value as u32));
        })),
    });
    save_synced_theme_with(|theme| save_settings(|settings| settings.theme = wire::Field::Is(theme.as_str().into())));
    rx::autorun(|| {
        if state::user_settings().is_hydrated() {
            let theme = state::user_settings().theme();
            rx::untracked(|| account_theme().update_server_theme(Some(&theme)));
        }
    })
    .forever();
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
