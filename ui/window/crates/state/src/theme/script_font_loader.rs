// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/fonts/ScriptFontLoader.ts

//! Fonts for scripts that few texts have come when the first such text is seen. The faces themselves stand in
//! the style sheets of the theme; `slots::LOAD_SCRIPT_FONT` brings them in.

use crate::slots::LOAD_SCRIPT_FONT;
use std::cell::RefCell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptChunk {
    NonLatin,
    Sc,
    Tc,
    Jp,
    Kr,
}

impl ScriptChunk {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NonLatin => "non-latin",
            Self::Sc => "sc",
            Self::Tc => "tc",
            Self::Jp => "jp",
            Self::Kr => "kr",
        }
    }
}

const HAN_CHUNKS: [ScriptChunk; 4] = [ScriptChunk::Jp, ScriptChunk::Sc, ScriptChunk::Tc, ScriptChunk::Kr];

thread_local! {
    static REQUESTED: RefCell<Vec<ScriptChunk>> = const { RefCell::new(Vec::new()) };
}

fn is_kana(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' | '\u{FF66}'..='\u{FF9D}')
}
fn is_hangul(c: char) -> bool {
    matches!(c, '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{A960}'..='\u{A97F}' | '\u{AC00}'..='\u{D7FF}')
}
fn is_han(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{2FFFF}')
}

fn request(chunk: ScriptChunk) {
    let is_new = REQUESTED.with_borrow_mut(|requested| {
        let is_new = !requested.contains(&chunk);
        if is_new {
            requested.push(chunk);
        }
        is_new
    });
    if is_new {
        LOAD_SCRIPT_FONT.call(chunk.as_str());
    }
}

fn cjk_chunk_for_language(language: &str) -> Option<ScriptChunk> {
    let tag = language.to_lowercase();
    let mut parts = tag.split('-');
    match parts.next()? {
        "ja" => Some(ScriptChunk::Jp),
        "ko" => Some(ScriptChunk::Kr),
        "zh" if parts.any(|part| matches!(part, "tw" | "hk" | "mo" | "hant")) => Some(ScriptChunk::Tc),
        "zh" => Some(ScriptChunk::Sc),
        _ => None,
    }
}

/// The same signs are drawn differently in Japan, China and Korea: the page's language decides, then
/// what is loaded already, then the languages of the system.
fn han_chunk_for_language(language: &str, system_languages: &[String], requested: &[ScriptChunk]) -> ScriptChunk {
    cjk_chunk_for_language(language)
        .or_else(|| HAN_CHUNKS.into_iter().find(|chunk| requested.contains(chunk)))
        .or_else(|| system_languages.iter().find_map(|language| cjk_chunk_for_language(language)))
        .unwrap_or(ScriptChunk::Sc)
}

fn document_language() -> String {
    view::dom::document().document_element().and_then(|root| root.get_attribute("lang")).unwrap_or_default()
}

fn preferred_languages() -> Vec<String> {
    view::dom::window().navigator().languages().iter().filter_map(|language| language.as_string()).collect()
}

/// Loads the font for a script (Japanese, Korean, ...) the first time a text of it is seen.
pub fn note_text(text: &str) {
    if text.is_ascii() {
        return;
    }
    let (mut kana, mut hangul, mut han) = (false, false, false);
    for c in text.chars().filter(|c| *c >= '\u{1100}') {
        kana |= is_kana(c);
        hangul |= is_hangul(c);
        han |= is_han(c);
    }
    if kana {
        request(ScriptChunk::Jp);
    }
    if hangul {
        request(ScriptChunk::Kr);
    }
    if han && !kana && !hangul {
        let requested = REQUESTED.with_borrow(Clone::clone);
        request(han_chunk_for_language(&document_language(), &preferred_languages(), &requested));
    }
}

/// `None` is the language of the page.
pub fn note_locale(language: Option<&str>) {
    let chunk = match language {
        Some(language) => cjk_chunk_for_language(language),
        None => cjk_chunk_for_language(&document_language()),
    };
    if let Some(chunk) = chunk {
        request(chunk);
    }
}

/// A second after the start, when there is time for it.
pub fn schedule_non_latin_script_faces() {
    view::spawn(async {
        host::timers::sleep(1000.0).await;
        request(ScriptChunk::NonLatin);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_font() {
        let han = |language, system: &[&str], requested: &[ScriptChunk]| {
            let system: Vec<String> = system.iter().map(|language| language.to_string()).collect();
            han_chunk_for_language(language, &system, requested)
        };
        assert_eq!(han("zh-Hant-HK", &[], &[]), ScriptChunk::Tc);
        assert_eq!(han("en", &["da", "ja-JP"], &[]), ScriptChunk::Jp);
        assert_eq!(han("en", &["ja-JP"], &[ScriptChunk::NonLatin, ScriptChunk::Kr]), ScriptChunk::Kr);
        assert_eq!(han("en", &[], &[]), ScriptChunk::Sc);
        assert!(is_kana('の') && is_hangul('한') && is_han('漢') && is_han('𠮷') && !is_han('a'));
    }
}
