// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/editor/CssOutline.ts

//! The rules of a text, for the list beside it. Folding of regions is in `code::lines`.

use super::code::lines::is_region;
use super::code::tree::{Kind, Tree};
use view::Str;

const LABEL_MAX_LENGTH: usize = 120;

#[derive(Clone, PartialEq, Debug)]
pub struct OutlineEntry {
    pub label: Str,
    pub from: usize,
    pub depth: usize,
    /// Between `#region` and `#endregion`.
    pub is_region: bool,
}

fn compact(text: &str) -> Str {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= LABEL_MAX_LENGTH {
        return text.into();
    }
    text.chars().take(LABEL_MAX_LENGTH - 1).chain(['…']).collect::<String>().into()
}
fn region_label(comment: &str) -> Option<Str> {
    let inside = comment.strip_prefix("/*")?.strip_suffix("*/")?;
    is_region(comment, "#region").then(|| compact(inside.trim_start().trim_start_matches("#region")))
}

pub fn css_outline(text: &str, tree: &Tree) -> Vec<OutlineEntry> {
    let mut entries = Vec::new();
    let mut regions = 0;
    for (index, node) in tree.nodes.iter().enumerate() {
        let is_rule = |index: usize| matches!(tree.kind(index), Kind::RuleSet | Kind::AtRule);
        let depth = || tree.up(node.parent).filter(|above| is_rule(*above)).count();
        if node.kind == Kind::Comment {
            let comment = tree.text(index, text);
            if let Some(label) = region_label(comment) {
                entries.push(OutlineEntry { label, from: node.from, depth: depth() + regions, is_region: true });
                regions += 1;
            } else if comment.ends_with("*/") && is_region(comment, "#endregion") {
                regions = regions.saturating_sub(1);
            }
        } else if is_rule(index) {
            let end = tree.block(index).map_or(node.to, |block| tree.nodes[block].from);
            let label = &text[node.from..end];
            let label = compact(label.strip_suffix(';').unwrap_or(label));
            entries.push(OutlineEntry { label, from: node.from, depth: depth() + regions, is_region: false });
        }
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_stand_under_what_they_are_in() {
        let text = "@import \"a\";\n/* #region  Rail */\n@media (width > 3px) {\n .a,\n .b { color: red }\n}\n/* #endregion */\nb {}";
        let entries = css_outline(text, &Tree::parse(text));
        let seen: Vec<_> = entries.iter().map(|entry| (&*entry.label, entry.depth, entry.is_region)).collect();
        let expected = [
            ("@import \"a\"", 0, false),
            ("Rail", 0, true),
            ("@media (width > 3px)", 1, false),
            (".a, .b", 2, false),
            ("b", 0, false),
        ];
        assert_eq!(seen, expected);
    }
}
