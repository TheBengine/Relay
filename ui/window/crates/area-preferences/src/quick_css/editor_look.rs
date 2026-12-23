// SPDX-License-Identifier: AGPL-3.0-or-later

//! The code field's style sheet, in the document it stands in: CodeMirror's own rules and the source's
//! `buildEditorTheme`, whose colours and letter size follow the theme and the settings.

use ui_base::theme::{theme, ThemeType};
use view::prelude::*;
use view::web::Document;

const STYLE_ID: &str = "quick-css-code-style";
const SHEET: &str = include_str!("code/editor.css");
/// Name, colour, and how much of it is left in a light theme.
const TOKENS: [(&str, &str, u32); 8] = [
    ("comment", "--text-tertiary", 65),
    ("property", "--text-link", 55),
    ("keyword", "--accent-purple", 65),
    ("tag", "--accent-success", 45),
    ("selector", "--accent-warning", 30),
    ("number", "--accent-success", 45),
    ("string", "--accent-danger", 65),
    ("punctuation", "--text-secondary", 75),
];

pub fn is_light() -> bool {
    theme().effective_theme() == ThemeType::Light
}

fn sheet(light: bool, font_size: u32) -> String {
    let mut rule = format!("\n.ͼk {{font-size: {font_size}px;");
    for (name, color, share) in TOKENS.iter().filter(|_| light) {
        rule += &format!(" --qcss-{name}: color-mix(in oklab, var({color}) {share}%, var(--text-primary));");
    }
    format!("{SHEET}{rule}}}\n")
}

/// First in the head, so that the window's own rules win.
pub fn set_editor_look(root: &HtmlElement, light: bool, font_size: u32) {
    let classes = root.class_list();
    let _ = classes.toggle_with_force("ͼ2", light);
    let _ = classes.toggle_with_force("ͼ3", !light);
    let Some(document) = root.owner_document() else { return };
    let Some(style) = document.get_element_by_id(STYLE_ID).or_else(|| new_style(&document)) else { return };
    let text = sheet(light, font_size);
    if style.text_content().as_deref() != Some(&text) {
        style.set_text_content(Some(&text));
    }
}
fn new_style(document: &Document) -> Option<web::Element> {
    let style = document.create_element("style").ok()?;
    style.set_id(STYLE_ID);
    let head = document.head()?;
    head.insert_before(&style, head.first_child().as_ref()).ok()?;
    Some(style)
}
