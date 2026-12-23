// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/utils/{TokenGroups,ThemeDefaultVariables}.ts

use base::tr;
use std::sync::LazyLock;
use ui_base::theme::{theme_variables, ThemeVariable};
use view::prelude::*;

const GROUP_ORDER: [&str; 20] = [
    "typography", "surfaces", "headers", "text", "brand", "status", "buttons", "borders", "alerts", "markup", "code", "tables",
    "messages", "forms", "layout", "scrolling", "motion", "layering", "media", "emoji",
];

pub struct TokenGroup {
    pub id: &'static str,
    fallback_label: &'static str,
    pub variables: Vec<&'static ThemeVariable>,
}

impl TokenGroup {
    pub fn label(&self) -> Str {
        match self.id {
            "typography" => tr!("Typography"),
            "surfaces" => tr!("Surfaces"),
            "text" => tr!("Text"),
            "brand" => tr!("Brand & accents"),
            "status" => tr!("Status indicators"),
            "buttons" => tr!("Buttons"),
            "borders" => tr!("Borders & focus"),
            "alerts" => tr!("Alerts & callouts"),
            "markup" => tr!("Markup & mentions"),
            "code" => tr!("Code & terminal"),
            "tables" => tr!("Tables"),
            "messages" => tr!("Messages"),
            "forms" => tr!("Forms"),
            "layout" => tr!("Layout"),
            "scrolling" => tr!("Scrolling"),
            "motion" => tr!("Motion"),
            "layering" => tr!("Layering"),
            "media" => tr!("Media"),
            "emoji" => tr!("Emoji"),
            "other" => tr!("Other"),
            _ => self.fallback_label.into(),
        }
    }
}

/// The theme's variables under the headings of "Colours and fonts".
pub fn token_groups() -> &'static [TokenGroup] {
    static GROUPS: LazyLock<Vec<TokenGroup>> = LazyLock::new(|| {
        let mut groups: Vec<TokenGroup> = Vec::new();
        for variable in theme_variables() {
            match groups.iter_mut().find(|group| group.id == variable.group_id) {
                Some(group) => group.variables.push(variable),
                None => groups.push(TokenGroup {
                    id: variable.group_id,
                    fallback_label: variable.group_label,
                    variables: vec![variable],
                }),
            }
        }
        groups.sort_by_key(|group| {
            (GROUP_ORDER.iter().position(|id| *id == group.id).unwrap_or(GROUP_ORDER.len()), group.id == "other", group.id)
        });
        groups
    });
    &GROUPS
}

/// "text chat" of `--text-chat`.
pub fn humanize_variable_name(variable: &str) -> String {
    variable.strip_prefix("--").unwrap_or(variable).replace(['-', '_'], " ")
}

pub fn matches_search(variable: &ThemeVariable, query: &str) -> bool {
    let name = humanize_variable_name(variable.name);
    [variable.name, &name, variable.group_label, variable.kind, variable.source].iter().any(|text| text.to_lowercase().contains(query))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_variable_has_a_group() {
        let groups = token_groups();
        assert_eq!(groups[0].id, "typography");
        assert_eq!(groups.iter().map(|group| group.variables.len()).sum::<usize>(), theme_variables().len());
        assert_eq!(humanize_variable_name("--text-chat_muted"), "text chat muted");
    }
}
