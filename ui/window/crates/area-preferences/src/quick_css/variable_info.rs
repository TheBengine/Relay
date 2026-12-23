// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/editor/{ThemeVariableInfo,CssCompletions}.ts

//! What is known of a CSS variable: whether it is a colour, its value now and its first values.

use super::code::page::{element, text_element};
use super::color_format::to_hex_color;
use crate::themes::token_groups::token_groups;
use base::tr;
use css::QuickCssEditorChrome as styles;
use std::collections::BTreeSet;
use ui_base::theme::{theme_library, theme_profile, theme_variable, ThemeVariable};
use view::prelude::*;
use view::web::{css as browser_css, Document};

/// `/(?<![\w-])(--[A-Za-z_][\w-]*)\s*:/g`
pub fn defined_variables(css: &str) -> BTreeSet<String> {
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let mut names = BTreeSet::new();
    let mut at = 0;
    while let Some(start) = css[at..].find("--").map(|found| at + found) {
        let end = css[start..].find(|c| !is_name(c)).map_or(css.len(), |end| start + end);
        at = end;
        let first = css[start + 2..end].chars().next();
        let named = first.is_some_and(|first| first.is_ascii_alphabetic() || first == '_') && !css[..start].ends_with(is_name);
        if named && css[end..].trim_start().starts_with(':') {
            names.insert(css[start..end].to_owned());
        }
    }
    names
}
/// Those that the themes set that are on.
pub fn enabled_theme_variables() -> BTreeSet<String> {
    untracked(|| defined_variables(&theme_library().theme_css_for(&theme_profile().enabled_theme_ids(), None)))
}

pub fn is_color_variable(name: &str) -> bool {
    theme_variable(name).is_some_and(|variable| variable.kind == "color")
}
pub fn variable_group_label(variable: &ThemeVariable) -> Str {
    let group = token_groups().iter().find(|group| group.id == variable.group_id);
    group.map_or_else(|| variable.group_label.into(), |group| group.label())
}

pub fn supports_color(value: &str) -> bool {
    browser_css::supports_with_value("color", value).unwrap_or(false)
}
pub fn current_variable_value(name: &str) -> String {
    let root = dom::document().document_element();
    let computed = root.and_then(|root| dom::window().get_computed_style(&root).ok().flatten());
    computed.and_then(|style| style.get_property_value(name).ok()).unwrap_or_default().trim().to_owned()
}
pub fn shown_value(name: &str) -> String {
    let value = current_variable_value(name);
    if value.is_empty() || !is_color_variable(name) {
        return value;
    }
    to_hex_color(&format!("var({name})")).unwrap_or(value)
}
fn shown_default(name: &str, value: &str) -> String {
    let fixed = !value.replace("var(--saturation-factor)", "").contains("var(");
    let color = (is_color_variable(name) && fixed).then(|| to_hex_color(value)).flatten();
    color.unwrap_or_else(|| value.to_owned())
}

pub fn swatch(document: &Document, color: &str) -> HtmlElement {
    let swatch = element(document, "span", styles::swatch);
    let _ = swatch.style().set_property("background", color);
    let _ = swatch.set_attribute("aria-hidden", "true");
    swatch
}

/// The rows of values beside a variable in the suggestions, and over one in the text.
pub fn variable_info(document: &Document, name: &str) -> HtmlElement {
    let root = element(document, "div", styles::info);
    let current = shown_value(name);
    let shown = if current.is_empty() { "—" } else { &*current };
    let mut rows = vec![(tr!("Current value {value}", value = shown), current.clone())];
    if let Some(variable) = theme_variable(name) {
        let (dark, light) = (shown_default(name, variable.dark), shown_default(name, variable.light));
        rows.push((tr!("Default in dark themes {value}", value = &dark), dark.clone()));
        rows.push((tr!("Default in light themes {value}", value = &light), light.clone()));
    }
    for (text, value) in rows {
        let row = element(document, "div", styles::infoRow);
        if is_color_variable(name) && !value.is_empty() && supports_color(&value) {
            let _ = row.append_child(&swatch(document, &value));
        }
        let _ = row.append_child(&document.create_text_node(&text));
        let _ = root.append_child(&row);
    }
    root
}
/// A line of the box over the text.
pub fn info_line(document: &Document, class: &str, text: &str) -> HtmlElement {
    text_element(document, "div", class, text)
}

#[cfg(test)]
mod tests {
    use super::defined_variables;

    #[test]
    fn variables_are_those_that_are_set() {
        let css = ":root { --a: 1; --b-c : 2 } .x--y: { color: var(--d); --1: 3; ---e: 4 }";
        assert_eq!(defined_variables(css).into_iter().collect::<Vec<_>>(), ["--a", "--b-c"]);
    }
}
