// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/commands/UserSettingsModalCommands.tsx

use super::user_settings_modal::UserSettingsModal;
use base::Str;
use state::user_settings;
use ui::commands::modal_commands;
use ui::state::modal::ModalType;
use view::prelude::*;

/// Without a tab: the first one, or "Privacy" until its choices have been looked through once.
pub fn open_user_settings_modal(tab: Option<&'static str>) {
    if tab.is_none() && rx::untracked(|| user_settings().is_privacy_setup_pending()) {
        push(Some("privacy_safety"), Some("connections".into()));
    } else {
        push(tab, None);
    }
}

pub fn push(tab: Option<&'static str>, subtab: Option<Str>) {
    let window = modal_commands::modal(move || {
        let subtab = subtab.clone();
        jsx! { <UserSettingsModal initialTab={tab} initialSubtab={subtab} /> }
    });
    modal_commands::push_with_key(window.of_type(ModalType::UserSettings), "user-settings");
}
