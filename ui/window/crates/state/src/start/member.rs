// SPDX-License-Identifier: AGPL-3.0-or-later

/// What these stores begin when the page starts: persistence, reactions, listeners.
pub fn start() {
    crate::member::member_list::start();
    crate::member::member_pending_edits::start();
    crate::member::member_search::start();
    crate::user::guild_settings_write_journal::start();
}
