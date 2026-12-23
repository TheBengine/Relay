// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/variables/ThemeVariableManifest.ts

use std::sync::LazyLock;

/// A CSS variable that a theme can set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeVariable {
    pub name: &'static str,
    /// `color`, `font`, `dimension`, `number`, `shadow`, `transition` or `other`
    pub kind: &'static str,
    pub group_id: &'static str,
    pub group_label: &'static str,
    /// Where the window sets it.
    pub source: &'static str,
    /// Its value in the dark theme.
    pub dark: &'static str,
    pub light: &'static str,
}

/// All of them, by name. The table is written by `scripts/theme.py`.
pub fn theme_variables() -> &'static [ThemeVariable] {
    static ALL: LazyLock<Vec<ThemeVariable>> = LazyLock::new(|| {
        let mut group = ("", "");
        let mut all: Vec<ThemeVariable> = Vec::new();
        for line in include_str!("theme_variables.txt").lines() {
            if let Some(opened) = line.strip_prefix('#') {
                group = opened.split_once('|').unwrap_or_default();
                continue;
            }
            let mut fields = line.split('|');
            let mut next = || fields.next();
            if let (Some(name), Some(kind), Some(source), Some(dark), light) = (next(), next(), next(), next(), next()) {
                let light = light.unwrap_or(dark);
                all.push(ThemeVariable { name, kind, group_id: group.0, group_label: group.1, source, dark, light });
            }
        }
        all.sort_by_key(|variable| variable.name);
        all
    });
    &ALL
}

pub fn theme_variable(name: &str) -> Option<&'static ThemeVariable> {
    let all = theme_variables();
    all.binary_search_by_key(&name, |variable| variable.name).ok().and_then(|at| all.get(at))
}
