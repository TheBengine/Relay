// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/section_registry/ThemesSections.ts
// Written by scripts/settings_tables.mjs. Do not edit.

use crate::user::settings_utils::settings_metadata::Section;

#[rustfmt::skip]
pub const ROWS: &[Section] = &[
    Section { id: "base-theme", tab: "themes", label: "Base theme", description: None, keywords: &["Theme", "Dark mode", "Light mode", "Dark", "Light", "Coal", "Colour scheme", "System theme", "Sync theme", "Theme sync", "Devices"], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "your-themes", tab: "themes", label: "Your themes", description: None, keywords: &["Theme library", "Theme files", "Import themes", "CSS"], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "colors-and-fonts", tab: "themes", label: "Colours and fonts", description: None, keywords: &["Colours", "Fonts", "Theme tokens", "Overrides", "Styling"], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "assets", tab: "themes", label: "Assets", description: None, keywords: &["Theme assets", "Local files", "Fonts"], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "share-and-back-up", tab: "themes", label: "Share and back up", description: None, keywords: &["Share theme", "Export themes", "Backup", "Reset theme"], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "quick-css", tab: "themes", label: "Quick CSS", description: None, keywords: &["CSS", "Custom", "Styling", "Sync"], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
];
