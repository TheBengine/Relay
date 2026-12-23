// SPDX-License-Identifier: AGPL-3.0-or-later

//! P12: settings: appearance, themes, chat, accessibility, language, keybinds, advanced.

mod accessibility_tab;
mod advanced;
mod appearance;
mod chat;
mod keybinds;
mod language_tab;
mod neko_sprite;
mod settings_preview;
mod quick_css;
mod shared_theme;
mod themes;

use state::slots;
use state::user::settings_utils::settings_tab_components::{register_inline_settings_tab, register_settings_tab};
use state::user::nickname_utils::format_name_for_streamer_mode;
use state::{runtime_config, users};
use ui::Trans;
use view::prelude::*;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    neko_sprite::register();
    register_settings_tab("appearance", |_| jsx! { <appearance::AppearanceTab /> });
    register_inline_settings_tab("appearance", |_| jsx! { <appearance::AppearanceInlineContent /> });
    register_settings_tab("themes", |_| jsx! { <themes::ThemesTab /> });
    register_inline_settings_tab("themes", |_| jsx! { <themes::ThemesInlineContent /> });
    ui::register_mirrored_layers();
    slots::OPEN_SHARED_THEME.fill(shared_theme::open_shared_theme);
    slots::QUICK_CSS_EDITOR.fill(|()| jsx! { <quick_css::QuickCssEditorHost /> });
    slots::TOGGLE_CUSTOM_CSS.fill(|()| themes::commands::toggle_custom_css());
    slots::TOGGLE_QUICK_CSS_EDITOR_FOCUS.fill(|()| themes::commands::toggle_quick_css_editor_focus());
    register_settings_tab("chat_settings", |_| jsx! { <chat::ChatSettingsTab /> });
    register_inline_settings_tab("chat_settings", |_| jsx! { <chat::ChatSettingsInlineContent /> });
    register_settings_tab("accessibility", |_| jsx! { <accessibility_tab::AccessibilityTab /> });
    register_inline_settings_tab("accessibility", |_| jsx! { <accessibility_tab::AccessibilityInlineContent /> });
    register_settings_tab("language", |_| jsx! { <language_tab::LanguageTab /> });
    register_settings_tab("keybinds", |_| jsx! { <keybinds::KeybindsTab /> });
    register_settings_tab("advanced_settings", |_| jsx! { <advanced::AdvancedSettingsTab /> });
    register_inline_settings_tab("advanced_settings", |page| {
        jsx! { <advanced::AdvancedSettingsInlineContent searchQuery={page.search_query.unwrap_or_default()} /> }
    });
}

/// Whose settings these are: the name and the host of the server.
fn account_labels() -> (Str, Str) {
    let username = users().current_user().map(|user| format_name_for_streamer_mode(&user.username)).unwrap_or_default();
    let instance = web::Url::new(&runtime_config().web_app_endpoint()).map(|url| url.host()).unwrap_or_default();
    (username.into(), instance.into())
}

/// A sentence as the source's `<Trans>` draws it.
fn said(text: impl Into<Str>) -> Node {
    let text = text.into();
    jsx! { <Trans>{text}</Trans> }
}

/// `AccessibilityCommands.update({name: value})`
macro_rules! set {
    ($($name:ident: $value:expr),*) => {
        ui_base::accessibility::accessibility()
            .update_settings(ui_base::accessibility::AccessibilityPatch { $($name: Some($value),)* ..Default::default() })
    };
}
/// `UserSettingsCommands.update({name: value})`
macro_rules! set_user {
    ($($name:ident: $value:expr),*) => {{
        let changed = base::wire::UserSettings { $($name: base::wire::Field::Is($value),)* ..Default::default() };
        let sent = state::user::user_settings_commands::update(changed);
        view::spawn(async move { drop(sent.await) });
    }};
}
use {set, set_user};
