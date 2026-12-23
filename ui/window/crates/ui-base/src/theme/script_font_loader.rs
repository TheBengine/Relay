// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/fonts/ScriptFontLoader.ts

//! The fonts for Chinese, Japanese and Korean are large, so the page only asks for their style files when
//! a text needs them. (Those for Arabic, Hebrew, Thai and the like are in the window's one style file already.)

use super::use_theme_css_variables::head;
use std::cell::RefCell;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Script {
    NonLatin,
    Jp,
    Sc,
    Tc,
    Kr,
}

impl Script {
    /// In the order in which a loaded font is preferred for Han characters.
    const ALL: [Self; 4] = [Self::Jp, Self::Sc, Self::Tc, Self::Kr];

    /// The file of the present window with the font "Fluxer Sans JP" and so on. The names
    /// change with the pinned client; `run/look.mjs` (`fonts`) says when.
    const fn file(self) -> &'static str {
        match self {
            Self::NonLatin => "/assets/523c53f22b5e4503.css",
            Self::Jp => "/assets/6ae1020494ac24d5.css",
            Self::Sc => "/assets/96a06aa98a274c66.css",
            Self::Tc => "/assets/40e3666f2d52bfe5.css",
            Self::Kr => "/assets/d956ee918b712bdc.css",
        }
    }
}

thread_local! {
    static REQUESTED: RefCell<Vec<Script>> = const { RefCell::new(Vec::new()) };
}

fn request(script: Script) {
    let new = REQUESTED.with_borrow_mut(|requested| {
        let new = !requested.contains(&script);
        if new {
            requested.push(script);
        }
        new
    });
    if !new {
        return;
    }
    let Ok(link) = dom::document().create_element("link") else { return };
    for (name, value) in [("rel", "stylesheet"), ("crossorigin", "anonymous"), ("href", script.file())] {
        let _ = link.set_attribute(name, value);
    }
    if let Some(head) = head() {
        let _ = head.append_child(&link);
    }
}

/// The faces for `non-latin` (Arabic, Hebrew, Thai and others), `sc`, `tc`, `jp` or `kr`, each once.
/// For whoever finds the script of a text itself.
pub fn load_script_faces(name: &str) {
    match name {
        "non-latin" => request(Script::NonLatin),
        "sc" => request(Script::Sc),
        "tc" => request(Script::Tc),
        "jp" => request(Script::Jp),
        "kr" => request(Script::Kr),
        _ => {}
    }
}

fn is_kana(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{31f0}'..='\u{31ff}' | '\u{ff66}'..='\u{ff9d}')
}
fn is_hangul(c: char) -> bool {
    matches!(c, '\u{1100}'..='\u{11ff}' | '\u{3130}'..='\u{318f}' | '\u{a960}'..='\u{a97f}' | '\u{ac00}'..='\u{d7ff}')
}
fn is_han(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{2ffff}')
}

fn script_of_language(language: &str) -> Option<Script> {
    let tag = language.to_lowercase();
    let mut parts = tag.split('-');
    match parts.next()? {
        "ja" => Some(Script::Jp),
        "ko" => Some(Script::Kr),
        "zh" if parts.any(|part| matches!(part, "tw" | "hk" | "mo" | "hant")) => Some(Script::Tc),
        "zh" => Some(Script::Sc),
        _ => None,
    }
}

fn document_language() -> String {
    dom::document().document_element().and_then(|root| root.get_attribute("lang")).unwrap_or_default()
}

fn script_for_han() -> Script {
    let loaded = || REQUESTED.with_borrow(|requested| Script::ALL.into_iter().find(|script| requested.contains(script)));
    let of_system = || {
        let languages = dom::window().navigator().languages();
        languages.iter().filter_map(|language| language.as_string()).find_map(|language| script_of_language(&language))
    };
    script_of_language(&document_language()).or_else(loaded).or_else(of_system).unwrap_or(Script::Sc)
}

/// Loads the font for a script the first time a text of it is seen: for every name and message that arrives.
pub fn note_text(text: &str) {
    // Everything these scripts use begins at U+1100, which is three bytes or more from 0xE1 on.
    if text.bytes().all(|byte| byte < 0xe1) {
        return;
    }
    let (mut kana, mut hangul, mut han) = (false, false, false);
    for c in text.chars() {
        kana |= is_kana(c);
        hangul |= is_hangul(c);
        han |= is_han(c);
    }
    if kana {
        request(Script::Jp);
    }
    if hangul {
        request(Script::Kr);
    }
    if han && !kana && !hangul {
        request(script_for_han());
    }
}

/// For the language of the window.
pub fn note_locale(language: &str) {
    if let Some(script) = script_of_language(language) {
        request(script);
    }
}
