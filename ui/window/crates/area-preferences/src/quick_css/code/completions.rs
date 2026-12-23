// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/editor/CssCompletions.ts and @codemirror/lang-css

//! What can stand at the cursor.

use super::fuzzy::fit;
use super::super::selectors::{on_screen_flx_values, semantic_attributes};
use super::super::variable_info::{defined_variables, enabled_theme_variables, variable_group_label};
use super::tree::{Kind, Tree};
use super::words;
use base::tr;
use std::collections::HashSet;
use std::rc::Rc;
use ui_base::theme::{theme_library, theme_variables};
use view::prelude::*;

pub const FLX: &str = "constant data-flx";

#[derive(Clone, PartialEq, Debug)]
pub enum Put {
    Label,
    Text(String),
    Snippet(&'static str),
}
#[derive(Clone, PartialEq, Debug)]
pub enum Info {
    None,
    Variable,
    Text(Str),
}
#[derive(Clone, PartialEq, Debug)]
pub struct Completion {
    pub label: String,
    pub shown: Option<String>,
    pub detail: Option<Str>,
    pub kind: &'static str,
    pub put: Put,
    pub info: Info,
    boost: i32,
}
impl Completion {
    fn new(label: impl Into<String>, kind: &'static str) -> Self {
        Self { label: label.into(), shown: None, detail: None, kind, put: Put::Label, info: Info::None, boost: 0 }
    }
    fn weight(&self) -> i32 {
        self.boost * 100 + if self.put == Put::Label { 0 } else { 10 } + if self.info == Info::None { 0 } else { 5 } + 1
    }
}

/// What one source has, for the text from there to the cursor.
pub struct Found {
    pub from: usize,
    pub options: Vec<Completion>,
}
pub struct Choice {
    pub completion: Rc<Completion>,
    pub from: usize,
    pub matched: Vec<(usize, usize)>,
}

fn words_of(words: &str, kind: &'static str) -> Vec<Completion> {
    words.split_whitespace().map(|word| Completion::new(word, kind)).collect()
}
/// Those the browser has.
fn properties() -> Vec<Completion> {
    thread_local!(static NAMES: Vec<String> = {
        let style = dom::document().body().map(|body| body.style());
        let mut names: Vec<String> = Vec::new();
        for name in style.iter().flat_map(|style| js_sys::Object::keys(style).to_vec()) {
            let is_text = style.as_ref().is_some_and(|style| js_sys::Reflect::get(style, &name).is_ok_and(|value| value.is_string()));
            let name = name.as_string().unwrap_or_default();
            if is_text && name != "cssText" && name != "cssFloat" && !name.starts_with(|c: char| c.is_ascii_digit()) {
                names.push(name.chars().flat_map(|c| c.is_ascii_uppercase().then_some('-').into_iter().chain([c.to_ascii_lowercase()])).collect());
            }
        }
        names.sort();
        names.dedup();
        names
    });
    NAMES.with(|names| {
        names.iter().map(|name| Completion { put: Put::Text(format!("{name}: ")), ..Completion::new(name, "property") }).collect()
    })
}
fn values() -> Vec<Completion> {
    [words_of(words::VALUES, "keyword"), words_of(words::COLORS, "constant")].concat()
}

struct Place<'a> {
    text: &'a str,
    tree: &'a Tree,
    at: usize,
    explicit: bool,
}
impl Place<'_> {
    fn before(&self) -> &str {
        &self.text[..self.at]
    }
    fn line(&self) -> &str {
        self.before().rsplit('\n').next().unwrap_or_default()
    }
    /// The end of the text that is made of such letters.
    fn token(&self, is: impl Fn(char) -> bool) -> &str {
        let before = self.before();
        let start = before.char_indices().rev().take_while(|(_, c)| is(*c)).last().map_or(self.at, |(at, _)| at);
        &before[start..]
    }
    fn found(&self, token: &str, options: Vec<Completion>) -> Option<Found> {
        Some(Found { from: self.at - token.len(), options })
    }
    fn is_in_declaration(&self) -> bool {
        let around = self.tree.up(self.tree.at(self.at, true)).map(|index| self.tree.kind(index));
        around.take_while(|kind| *kind != Kind::Block).any(|kind| kind == Kind::Declaration)
    }

    fn css(&self) -> Option<Found> {
        let index = self.tree.at(self.at, true);
        let node = self.tree.nodes[index];
        let written = &self.text[node.from..self.at];
        let is_in = |wanted: Kind| self.tree.up(index).skip(1).any(|index| self.tree.kind(index) == wanted);
        match node.kind {
            Kind::PropertyName => return self.found(written, properties()),
            Kind::ValueName => return self.found(written, values()),
            Kind::PseudoClassName => return self.found(written, words_of(words::PSEUDO_CLASSES, "class")),
            Kind::VariableName => {
                let names = defined_variables(self.text).into_iter().map(|name| Completion::new(name, "variable"));
                return self.found(written, names.collect());
            }
            Kind::TagName if is_in(Kind::Block) => return self.found(written, properties()),
            Kind::TagName => return self.found(written, words_of(words::TAGS, "type")),
            Kind::AtKeyword => return self.found(written, words_of(words::AT_RULES, "keyword")),
            _ => {}
        }
        if !self.explicit {
            return None;
        }
        let around = self.tree.up(index).map(|index| self.tree.kind(index));
        let around = around.into_iter().find(|kind| {
            matches!(kind, Kind::ArgList | Kind::Declaration | Kind::Block | Kind::RuleSet | Kind::Comment | Kind::StringLiteral)
        });
        match around {
            Some(Kind::ArgList) => self.found("", values()),
            Some(Kind::Declaration) if self.before().trim_end().ends_with(':') => self.found("", values()),
            Some(Kind::Block) => self.found("", properties()),
            Some(Kind::RuleSet) if self.before().ends_with(':') => self.found("", words_of(words::PSEUDO_CLASSES, "class")),
            _ => None,
        }
    }

    fn all_variables(&self) -> Vec<Completion> {
        let mut options: Vec<Completion> = theme_variables().iter().map(|variable| Completion {
            detail: Some(variable_group_label(variable)),
            info: Info::Variable,
            boost: 1,
            ..Completion::new(variable.name, "variable")
        }).collect();
        let known: HashSet<&str> = theme_variables().iter().map(|variable| variable.name).collect();
        let (own, themes) = (defined_variables(self.text), enabled_theme_variables());
        options.extend(own.union(&themes).filter(|name| !known.contains(&***name)).map(|name| Completion::new(name, "variable")));
        options
    }
    fn variables(&self) -> Option<Found> {
        let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
        let token = self.token(is_name);
        let start = &self.before()[..self.at - token.len()];
        if start.trim_end().ends_with("var(") {
            if !self.explicit && token.is_empty() && !start.ends_with('(') {
                return None;
            }
            return self.found(token, self.all_variables());
        }
        let line = self.line();
        let start = line[..line.len() - token.len().min(line.len())].trim_end();
        if !token.starts_with("--") || !(start.is_empty() || start.ends_with(['{', ';'])) {
            return None;
        }
        let options = self.all_variables().into_iter();
        self.found(token, options.map(|option| Completion { put: Put::Text(format!("{}: ", option.label)), ..option }).collect())
    }

    /// `[data-flx="..`
    fn flx_values(&self) -> Option<Found> {
        let token = self.token(|c| !matches!(c, '"' | '\'' | ']') && !c.is_whitespace());
        let token = token.rsplit('=').next().unwrap_or_default();
        let start = &self.before()[..self.at - token.len()];
        let start = start.strip_suffix(['"', '\'']).unwrap_or(start).trim_end().strip_suffix('=')?;
        let start = start.strip_suffix(['~', '|', '^', '$', '*']).unwrap_or(start);
        if !start.trim_end().ends_with("[data-flx") {
            return None;
        }
        self.found(token, on_screen_flx_values().into_iter().map(|value| Completion::new(value, FLX)).collect())
    }
    fn attributes(&self) -> Option<Found> {
        let token = self.token(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if !self.before()[..self.at - token.len()].ends_with('[') || self.is_in_declaration() {
            return None;
        }
        let mut options = vec![Completion { boost: 2, ..Completion::new("data-flx", "property") }];
        options.extend(semantic_attributes().into_iter().map(|(name, description)| {
            Completion { info: Info::Text(description), ..Completion::new(name, "property") }
        }));
        self.found(token, options)
    }
    fn references(&self) -> Option<Found> {
        let token = self.token(|c| !matches!(c, '"' | '\'' | ')' | '(') && !c.is_whitespace());
        let start = &self.before()[..self.at - token.len()];
        if !start.strip_suffix(['"', '\'']).unwrap_or(start).trim_end().ends_with("url(") {
            return None;
        }
        let assets = untracked(|| theme_library().assets());
        self.found(token, assets.iter().map(|asset| {
            let name = String::from(js_sys::encode_uri_component(&asset.name));
            Completion {
                shown: Some(asset.name.to_string()),
                detail: Some(tr!("Asset")),
                ..Completion::new(format!("fluxer-theme-asset://{name}"), "text")
            }
        }).collect())
    }
    fn snippets(&self) -> Option<Found> {
        let word = self.token(|c| c.is_ascii_alphanumeric() || matches!(c, '@' | ':' | '_' | '-'));
        let line = self.line();
        if (word.is_empty() && !self.explicit) || self.is_in_declaration() || !line[..line.len() - word.len()].trim().is_empty() {
            return None;
        }
        let snippet = |label: &str, detail: Str, text| {
            Completion { detail: Some(detail), put: Put::Snippet(text), ..Completion::new(label, "keyword") }
        };
        self.found(word, vec![
            snippet("@media", tr!("Apply rules at some window sizes"), "@media (max-width: #{600px}) {\n\t#{}\n}"),
            snippet("@supports", tr!("Apply rules when the browser supports a feature"), "@supports (#{display: grid}) {\n\t#{}\n}"),
            snippet(":root", tr!("Change Relay variables"), ":root {\n\t#{}\n}"),
            snippet(
                "@font-face",
                tr!("Load a font from your assets"),
                "@font-face {\n\tfont-family: \"#{name}\";\n\tsrc: url(fluxer-theme-asset://#{file.woff2});\n}",
            ),
            snippet("hide", tr!("Hide an element"), "[data-flx=\"#{}\"] {\n\tdisplay: none;\n}"),
        ])
    }
}

/// What fits at the place, the best first.
pub fn complete(text: &str, tree: &Tree, at: usize, explicit: bool) -> Vec<Choice> {
    let place = Place { text, tree, at, explicit };
    let is_text = matches!(tree.kind(tree.at(at, true)), Kind::Comment);
    let found = if is_text { Vec::new() } else {
        vec![place.css(), place.variables(), place.flx_values(), place.attributes(), place.references(), place.snippets()]
    };
    let mut choices: Vec<(i32, Choice)> = Vec::new();
    for Found { from, options } in found.into_iter().flatten() {
        let pattern = &text[from..at];
        choices.extend(options.into_iter().filter_map(|completion| {
            let fit = fit(pattern, &completion.label)?;
            let matched = if completion.shown.is_some() { Vec::new() } else { fit.matched };
            Some((fit.score + completion.boost, Choice { completion: Rc::new(completion), from, matched }))
        }));
    }
    choices.sort_by(|(one_score, one), (other_score, other)| {
        let name = |choice: &Choice| choice.completion.label.to_lowercase();
        other_score.cmp(one_score).then_with(|| name(one).cmp(&name(other)))
    });
    let mut result: Vec<Choice> = Vec::new();
    let mut last: Option<Rc<Completion>> = None;
    for (_, choice) in choices {
        let new = choice.completion.clone();
        let same = last.is_some_and(|last| {
            last.label == new.label && last.detail == new.detail && last.kind == new.kind && last.put == new.put && last.boost == new.boost
        });
        if !same {
            result.push(choice);
        } else if let Some(kept) = result.last_mut().filter(|kept| new.weight() > kept.completion.weight()) {
            *kept = choice;
        }
        last = Some(new);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(text: &str) -> (Tree, usize) {
        (Tree::parse(text), text.len())
    }

    #[test]
    fn the_right_words_for_the_place() {
        let labels = |text: &str, wanted: &str| {
            let (tree, at) = place(text);
            let place = Place { text, tree: &tree, at, explicit: false };
            let options = place.css().map(|found| found.options).unwrap_or_default();
            options.iter().any(|option| option.label == wanted)
        };
        assert!(labels("a:ho", "hover"));
        assert!(labels("a { color: re", "red"));
        assert!(labels("@me", "@media"));
        assert!(labels("di", "div"));
        assert!(!labels("a { color: re", "div"));
    }

    #[test]
    fn snippets_stand_at_the_start_of_a_line() {
        let found = |text: &str| {
            let (tree, at) = place(text);
            Place { text, tree: &tree, at, explicit: false }.snippets().map(|found| found.from)
        };
        assert_eq!(found("  @me"), Some(2));
        assert_eq!(found("a @me"), None);
        assert_eq!(found("a { color: re"), None);
        assert_eq!(found(""), None);
    }
}
