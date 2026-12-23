// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/QuickCssEditorSettings.tsx

use super::preferences::{change_preferences, preferences, Preferences, EDITOR_FONT_SIZES, EDITOR_TAB_SIZES};
use base::tr;
use css::QuickCssEditor as styles;
use ui::combobox::{Combobox, ComboboxDensity, ComboboxOption};
use ui::components::form::Switch;
use view::prelude::*;

fn sizes(label: Str, name: &str, value: u32, options: Vec<ComboboxOption>, set: fn(&mut Preferences, u32)) -> Node {
    let change = move |value: Option<Str>| {
        if let Some(size) = value.and_then(|value| value.parse().ok()) {
            change_preferences(|preferences| set(preferences, size));
        }
    };
    jsx! {
        <Combobox label={label} value={value.to_string()} options={options} onChange={change} density={ComboboxDensity::Compact}
            data-flx={format!("theme-settings.quick-css-editor-settings.{name}")} />
    }
}
fn option(size: u32, label: Str) -> ComboboxOption {
    ComboboxOption::new(size.to_string(), label)
}
fn switch(label: Str, note: Option<Str>, name: &str, value: bool, set: fn(&mut Preferences, bool)) -> Node {
    jsx! {
        <Switch compact label={label} description={note.into_node()} value={value} onChange={move |on| change_preferences(|preferences| set(preferences, on))}
            data-flx={format!("theme-settings.quick-css-editor-settings.{name}")} />
    }
}

#[component]
pub fn QuickCssEditorSettings() -> Node {
    let now = preferences();
    let font_sizes = EDITOR_FONT_SIZES.iter().map(|size| option(*size, tr!("{size} px", size = size))).collect();
    let tab_sizes = EDITOR_TAB_SIZES.iter().map(|size| {
        option(*size, tr!("{count, plural, one {# space} other {# spaces}}", count = size))
    }).collect();
    let live = tr!("When this is off, changes show in the app when you select \"Apply changes\".");
    jsx! {
        <div className={styles::settings} data-flx="theme-settings.quick-css-editor-settings.root">
            {sizes(tr!("Font size"), "font-size", now.font_size, font_sizes, |all, size| all.font_size = size)}
            {sizes(tr!("Tab size"), "tab-size", now.tab_size, tab_sizes, |all, size| all.tab_size = size)}
            {switch(tr!("Indent with tabs"), None, "indent-with-tabs", now.indent_with_tabs, |all, on| all.indent_with_tabs = on)}
            {switch(tr!("Wrap long lines"), None, "wrap-lines", now.wrap_lines, |all, on| all.wrap_lines = on)}
            {switch(tr!("Line numbers"), None, "line-numbers", now.line_numbers, |all, on| all.line_numbers = on)}
            {switch(tr!("Show completions as you type"), None, "complete-while-typing", now.complete_while_typing,
                |all, on| all.complete_while_typing = on)}
            {switch(tr!("Live preview"), Some(live), "live-preview", now.live_preview, |all, on| all.live_preview = on)}
        </div>
    }
}
