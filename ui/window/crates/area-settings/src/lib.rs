// SPDX-License-Identifier: AGPL-3.0-or-later

//! P11: settings window, account, profile, privacy, notifications.

mod dialogs;
mod guild;
mod user;

use base::Str;
use state::slots;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    slots::OPEN_USER_SETTINGS.fill(user::user_settings_modal_commands::open_user_settings_modal);
    slots::OPEN_USER_SETTINGS_SECTION
        .fill(|(tab, section): (&'static str, Str)| user::user_settings_modal_commands::push(Some(tab), Some(section)));
    user::tabs::register();
    slots::SETTINGS_CONTEXT_MENU.fill(user::settings_context_menu::settings_context_menu);
    slots::OPEN_GUILD_NOTIFICATION_SETTINGS.fill(guild::guild_notification_settings_modal::open);
    slots::OPEN_GUILD_FOLDER_SETTINGS.fill(guild::guild_folder_settings_modal::open);
    slots::CHOOSE_IMAGE.fill(user::choose_image::choose_image);
    slots::SELECT_USER_SETTINGS_TAB.fill(user::user_settings_modal::select_tab);
}
