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

use state::user::settings_utils::settings_tab_components::{register_inline_settings_tab, register_settings_tab};
use ui::Trans;
use view::prelude::*;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    neko_sprite::register();
    register_settings_tab("appearance", |_| jsx! { <appearance::AppearanceTab /> });
    register_inline_settings_tab("appearance", |_| jsx! { <appearance::AppearanceInlineContent /> });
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
