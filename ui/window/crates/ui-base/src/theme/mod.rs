// SPDX-License-Identifier: AGPL-3.0-or-later

//! Colours, sizes and the user's own CSS.
//!
//! At the start, once `host::storage` has the account's values: `migrate_theme_profiles().await`. Then, in the
//! window's outermost component, in this order: [`use_rem_scale_tracking`], [`use_page_classes`],
//! [`use_theme_css_variables`], [`use_instance_custom_css`], [`use_custom_theme_style`]; [`use_holiday_classes`]
//! in the one with the pages.

mod account_theme;
pub mod attachment_cdn_url;
mod color_system_palette;
mod css_tokenizer;
mod custom_css_off;
mod holiday_class_utils;
mod instance_brand_colors;
mod message_layout_attributes;
pub mod rem_from_px;
mod script_font_loader;
#[allow(clippy::module_inception)]
mod theme;
mod theme_css_url_gate;
mod theme_css_utils;
mod theme_library;
mod theme_library_db;
mod theme_profile;
mod theme_profile_commands;
mod theme_profile_migration;
mod theme_variables;
mod use_custom_theme_style;
mod use_holiday_classes;
mod use_page_classes;
mod use_theme_css_variables;
mod use_theme_exists;
mod windows_font;

pub use account_theme::{account_theme, AccountTheme, ThemeType};
pub use holiday_class_utils::{active_holiday_slugs, milliseconds_until_next_local_midnight};
pub use instance_brand_colors::{instance_brand_variables, INSTANCE_BRAND_VARIABLES};
pub use message_layout_attributes::*;
pub use custom_css_off::{capture_custom_css_off_from_location, custom_css_off, CustomCssOff};
pub use rem_from_px::rem_from_px;
pub use script_font_loader::{load_script_faces, note_locale, note_text};
pub use theme::{theme, Theme};
pub use theme_css_url_gate::{
    gate_theme_css, trustable_site_of, ThemeCssGatePolicy, ThemeCssGateResult, REJECTED_CSS_URL,
};
pub use theme_css_utils::{
    create_theme_asset_reference, find_missing_theme_css_references, parse_theme_metadata, upsert_theme_css_header,
    ThemeCssReferenceProblem, ThemeMetadata,
};
pub use theme_library::{
    theme_library, ThemeExportPayload, ThemeLibrary, ThemeLibraryAsset, ThemeLibraryTheme, ThemeSource,
};
pub use theme_profile::{theme_profile, ThemePreview, ThemeProfile};
pub use theme_profile_commands::*;
pub use theme_profile_migration::migrate_theme_profiles;
pub use theme_variables::{theme_variable, theme_variables, ThemeVariable};
pub use use_custom_theme_style::{
    is_user_stylesheet, refresh_attachment_urls_with, use_custom_theme_style, use_instance_custom_css,
    CustomThemeStyle,
};
pub use use_holiday_classes::use_holiday_classes;
pub use use_page_classes::{guess_platform, use_document_class, use_page_classes};
pub use use_theme_css_variables::{use_theme_css_variables, ThemeCssVariables};
pub use use_theme_exists::{theme_css_url, use_theme_exists, ThemeExistsStatus};
pub use windows_font::{windows_font, WindowsFont, WINDOWS_FONT_CHANGED_AT_MS};

/// Follows the page's text size, which sizes in script are worked out from (`useRemScaleTracking`).
pub fn use_rem_scale_tracking() {
    view::use_layout_effect((), || {
        let tracking = rem_from_px::RemScaleTracking::start(&view::dom::document());
        move || drop(tracking)
    });
}
