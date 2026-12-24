// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/editor/EditorPreferences.ts

use host::storage::{app, keys};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use view::prelude::*;

pub const EDITOR_FONT_SIZES: [u32; 8] = [11, 12, 13, 14, 15, 16, 18, 20];
pub const EDITOR_TAB_SIZES: [u32; 3] = [2, 4, 8];

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    pub font_size: u32,
    pub tab_size: u32,
    pub indent_with_tabs: bool,
    pub wrap_lines: bool,
    pub line_numbers: bool,
    pub complete_while_typing: bool,
    pub live_preview: bool,
}
const USUAL: Preferences = Preferences {
    font_size: 13,
    tab_size: 4,
    indent_with_tabs: true,
    wrap_lines: true,
    line_numbers: true,
    complete_while_typing: true,
    live_preview: true,
};

impl Preferences {
    /// One level of indentation.
    pub fn indent(&self) -> String {
        if self.indent_with_tabs { "\t".to_owned() } else { " ".repeat(self.tab_size as usize) }
    }
}

fn read(stored: Option<Str>) -> Preferences {
    let stored: Value = stored.and_then(|stored| serde_json::from_str(&stored).ok()).unwrap_or_default();
    let size = |name: &str, sizes: &[u32], usual| {
        sizes.iter().copied().find(|size| stored[name].as_f64() == Some(f64::from(*size))).unwrap_or(usual)
    };
    let on = |name: &str| stored[name].as_bool().unwrap_or(true);
    Preferences {
        font_size: size("fontSize", &EDITOR_FONT_SIZES, USUAL.font_size),
        tab_size: size("tabSize", &EDITOR_TAB_SIZES, USUAL.tab_size),
        indent_with_tabs: on("indentWithTabs"),
        wrap_lines: on("wrapLines"),
        line_numbers: on("lineNumbers"),
        complete_while_typing: on("completeWhileTyping"),
        live_preview: on("livePreview"),
    }
}

rx::store! {
    fn store() -> Obs<Preferences> = Obs::new(read(app().get(keys::QUICK_CSS_EDITOR_PREFERENCES).map(Into::into)));
}

pub fn preferences() -> Preferences {
    store().get()
}
pub fn change_preferences(change: impl FnOnce(&mut Preferences)) {
    store().update(change);
    let text = serde_json::to_string(&store().get_untracked()).unwrap_or_default();
    app().set(keys::QUICK_CSS_EDITOR_PREFERENCES, text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_not_offered_is_as_usual() {
        let read = |text: &str| read(Some(text.to_owned().into()));
        assert_eq!(read("[]"), USUAL);
        let some = read(r#"{"fontSize":17,"tabSize":2,"wrapLines":false,"lineNumbers":"no"}"#);
        assert_eq!(some, Preferences { tab_size: 2, wrap_lines: false, ..USUAL });
    }
}
