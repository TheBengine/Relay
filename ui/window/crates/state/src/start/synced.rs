// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::{accessibility, messaging, presence, search, user};

/// What these stores begin when the page starts: persistence, reactions, listeners.
pub fn start() {
    user::user_settings::start();
    user::advanced_settings::start();
    user::privacy_preferences::start();
    accessibility::start();
    messaging::chat_input_settings::start();
    messaging::spellcheck::start();
    search::url_template_providers::start();
    presence::local_presence::start();
    user::status_expiry::start();
}
