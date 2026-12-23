// SPDX-License-Identifier: AGPL-3.0-or-later

/// What these stores begin when the page starts: persistence, reactions, listeners.
pub fn start() {
    crate::app::runtime_config_effects::install_runtime_config_effects();
    crate::streamer_mode::streamer_mode::start();
    crate::user::status_page::start();
    crate::theme::script_font_loader::schedule_non_latin_script_faces();
}
