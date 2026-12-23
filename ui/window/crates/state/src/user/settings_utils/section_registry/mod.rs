// SPDX-License-Identifier: AGPL-3.0-or-later
// Written by scripts/settings_tables.mjs. Do not edit.

use super::settings_metadata::Section;

mod accessibility_sections;
mod account_security_sections;
mod appearance_sections;
mod chat_settings_sections;
mod general_settings_sections;
mod notifications_sections;
mod themes_sections;
mod voice_video_sections;

pub const ALL: &[&[Section]] = &[
    general_settings_sections::ROWS,
    appearance_sections::ROWS,
    themes_sections::ROWS,
    accessibility_sections::ROWS,
    chat_settings_sections::ROWS,
    voice_video_sections::ROWS,
    account_security_sections::ROWS,
    notifications_sections::ROWS,
];
