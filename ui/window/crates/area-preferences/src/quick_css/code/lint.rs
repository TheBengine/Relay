// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/editor/CssLint.ts

//! What is wrong with the CSS, in words.

use super::buffer::byte_at;
use super::super::variable_info::{defined_variables, enabled_theme_variables};
use super::tree::{Fault, Kind, Tree};
use base::tr;
use shared::theme_settings::applied_css;
use std::cell::RefCell;
use std::collections::HashMap;
use ui_base::theme::{find_missing_theme_css_references, theme_library, theme_variable};
use view::prelude::*;
use view::web::css as browser_css;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Severity {
    Error,
    Warning,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Problem {
    pub from: usize,
    pub to: usize,
    pub severity: Severity,
    pub message: Str,
}

/// Newer than what the browser that people have may know.
const DESKTOP_ONLY_PROPERTIES: [&str; 18] = [
    "anchor-name", "anchor-scope", "app-region", "field-sizing", "interpolate-size", "position-anchor", "position-area",
    "position-try", "position-try-fallbacks", "position-try-order", "position-visibility", "reading-flow", "reading-order",
    "scroll-marker-group", "scroll-target-group", "text-box", "text-box-edge", "text-box-trim",
];

fn is_known_property(name: &str) -> bool {
    thread_local!(static KNOWN: RefCell<HashMap<String, bool>> = RefCell::default());
    let key = name.to_lowercase();
    if key.starts_with('-') || DESKTOP_ONLY_PROPERTIES.contains(&&*key) {
        return true;
    }
    KNOWN.with_borrow_mut(|known| {
        *known.entry(key.clone()).or_insert_with(|| browser_css::supports_with_value(&key, "initial").unwrap_or(true))
    })
}
/// `/^[A-Za-z][\w-]*__[\w-]+___[\w-]{6}$/`
fn is_hashed_class(name: &str) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let hash = name.char_indices().rev().nth(5).map_or(0, |(at, _)| at);
    let (start, hash) = name.split_at(hash);
    let inside = start.strip_suffix("___").and_then(|start| start.find("__").map(|at| start.len() > at + 2 && at > 0));
    hash.len() == 6 && inside == Some(true) && name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.chars().all(word)
}

fn fault_message(fault: Fault, text: &str) -> Str {
    match fault {
        Fault::Unknown => tr!("This CSS can't be parsed."),
        Fault::StrayBrace => tr!("This closing brace has no opening brace."),
        Fault::OpenBlock => tr!("This block is never closed. Add a closing brace after its last rule."),
        Fault::OpenString => tr!("This text is never closed. Add a {quote} at its end.", quote = text.get(..1).unwrap_or_default()),
        Fault::MissingSemicolon => tr!("Add \";\" at the end of this line."),
        Fault::MissingColon => tr!("Add \":\" between the property and its value."),
    }
}

/// What cannot be read as CSS.
pub fn errors(text: &str, tree: &Tree) -> Vec<Problem> {
    let shown = |problem: &super::tree::Problem| {
        let next = text[problem.from..].chars().next().filter(|c| *c != '\n').map_or(0, char::len_utf8);
        let to = if problem.to > problem.from { problem.to } else { problem.from + next };
        let message = fault_message(problem.fault, &text[problem.from..problem.to]);
        Problem { from: problem.from, to, severity: Severity::Error, message }
    };
    tree.problems.iter().map(shown).collect()
}

pub fn lint(text: &str, tree: &Tree) -> Vec<Problem> {
    let line_end = |place: usize| text[place..].find('\n').map_or(text.len(), |end| place + end);
    let mut problems = errors(text, tree);
    let (own, themes) = (defined_variables(text), enabled_theme_variables());
    let mut warn = |index: usize, message: Str| {
        let node = tree.nodes[index];
        problems.push(Problem { from: node.from, to: node.to, severity: Severity::Warning, message });
    };
    for (index, node) in tree.nodes.iter().enumerate() {
        let written = tree.text(index, text);
        match node.kind {
            Kind::CallExpression => {
                if tree.child(index, Kind::Callee).map(|callee| tree.text(callee, text)) != Some("var") {
                    continue;
                }
                let Some(list) = tree.child(index, Kind::ArgList) else { continue };
                let Some(variable) = tree.child(list, Kind::VariableName) else { continue };
                let has_fallback = tree.children(list).any(|child| tree.text(child, text) == ",");
                let name = tree.text(variable, text);
                if !has_fallback && theme_variable(name).is_none() && !own.contains(name) && !themes.contains(name) {
                    warn(variable, tr!("--{name} isn't a Relay variable and isn't set anywhere in your CSS.", name = &name[2.min(name.len())..]));
                }
            }
            Kind::ClassName if is_hashed_class(written) => {
                warn(index, tr!("This class name changes with every Relay update. Use a [data-flx] selector."));
            }
            Kind::PropertyName if !written.starts_with("--") => {
                let owner = tree.up(index).nth(3).map(|owner| tree.kind(owner));
                if matches!(owner, Some(Kind::RuleSet | Kind::KeyframeList)) && !is_known_property(written) {
                    warn(index, tr!("This browser doesn't know the property {property}.", property = written));
                }
            }
            Kind::Comment if written.len() < 4 || !written.ends_with("*/") => {
                let to = node.to.min(line_end(node.from));
                let message = tr!("This comment is never closed. Add \"*/\" at its end.");
                problems.push(Problem { from: node.from, to, severity: Severity::Error, message });
                break;
            }
            _ => {}
        }
    }
    let applied = applied_css();
    let (missing, blocked, rejected) = untracked(|| (applied.missing_references(), applied.blocked_urls(), applied.css_rejected()));
    let error = |from, to, message| Problem { from, to, severity: Severity::Error, message };
    let assets = untracked(|| theme_library().assets());
    for problem in find_missing_theme_css_references(text, &assets) {
        let name = &problem.reference;
        let message = if problem.is_asset {
            tr!("Relay can't find the asset \"{name}\".", name = name)
        } else if missing.iter().any(|missing| **missing == **name) || !name.is_empty() {
            tr!("Relay can't find the file \"{path}\".", path = name)
        } else {
            continue;
        };
        problems.push(error(byte_at(text, problem.from as usize), byte_at(text, problem.to as usize), message));
    }
    for url in blocked.iter().filter(|url| !url.is_empty()) {
        for (at, _) in text.match_indices(&**url) {
            problems.push(error(at, at + url.len(), tr!("Relay blocked loading {url}. Upload it as an asset.", url = url)));
        }
    }
    if rejected {
        let first = text.chars().next().map_or(0, char::len_utf8);
        problems.push(error(0, first, tr!("Relay couldn't apply this CSS. Check it for a broken comment, string or bracket.")));
    }
    problems.sort_by_key(|problem| problem.from);
    problems
}

#[cfg(test)]
mod tests {
    #[test]
    fn hashed_classes() {
        assert!(super::is_hashed_class("QuickCssEditor.module__body___M2M5eT".split_once('.').map_or("", |(_, name)| name)));
        assert!(!super::is_hashed_class("message__body"));
        assert!(!super::is_hashed_class("___M2M5eT"));
    }
}
