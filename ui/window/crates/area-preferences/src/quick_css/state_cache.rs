// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/editor/EditorStateCache.ts

//! The text, cursor and undo steps of each file, also after the window was closed.

use super::code::view::Editor;
use host::storage::{app, keys};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use ui_base::accessibility::normalize_custom_theme_css;
use view::prelude::*;

const STORED_HISTORY_LIMIT: usize = 8;
const STORED_HISTORY_MAX_CHARS: usize = 512 * 1024;

pub struct CachedEditorState {
    pub doc: Str,
    pub json: Value,
    pub scroll_top: i32,
}
struct Entry {
    /// What was stored when it was kept.
    source: Str,
    state: Rc<CachedEditorState>,
}
thread_local!(static ENTRIES: RefCell<HashMap<Str, Entry>> = RefCell::default());

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredHistory {
    key: Str,
    doc: Str,
    json: serde_json::Map<String, Value>,
    saved_at: f64,
}

fn same_css(left: &Str, right: &Str) -> bool {
    normalize_custom_theme_css(Some(left.clone())) == normalize_custom_theme_css(Some(right.clone()))
}
fn read_stored() -> Vec<StoredHistory> {
    let stored = app().get(keys::QUICK_CSS_EDITOR_HISTORY);
    let stored: Vec<Value> = stored.and_then(|stored| serde_json::from_str(&stored).ok()).unwrap_or_default();
    stored.into_iter().filter_map(|item| serde_json::from_value(item).ok()).collect()
}
fn store(key: &Str, state: &CachedEditorState) {
    let Value::Object(json) = state.json.clone() else { return };
    let item = StoredHistory { key: key.clone(), doc: state.doc.clone(), json, saved_at: js_sys::Date::now() };
    let mut all = read_stored();
    all.retain(|stored| stored.key != *key);
    if serde_json::to_string(&item).is_ok_and(|text| text.len() <= STORED_HISTORY_MAX_CHARS) {
        all.push(item);
    }
    all.sort_by(|left, right| right.saved_at.total_cmp(&left.saved_at));
    all.truncate(STORED_HISTORY_LIMIT);
    app().set(keys::QUICK_CSS_EDITOR_HISTORY, serde_json::to_string(&all).unwrap_or_default());
}

/// `None` when the file has changed since.
pub fn read_cached_editor_state(key: &Str, stored_css: &Str) -> Option<Rc<CachedEditorState>> {
    let known = ENTRIES.with_borrow_mut(|entries| {
        let entry = entries.get(key)?;
        if entry.source == *stored_css || same_css(&entry.state.doc, stored_css) {
            return Some(entry.state.clone());
        }
        entries.remove(key);
        None
    });
    known.or_else(|| {
        let stored = read_stored().into_iter().find(|item| item.key == *key)?;
        let same = same_css(&stored.doc, stored_css);
        same.then(|| Rc::new(CachedEditorState { doc: stored.doc, json: Value::Object(stored.json), scroll_top: 0 }))
    })
}

pub fn write_cached_editor_state(key: &Str, stored_css: Str, editor: &Editor) {
    let state = Rc::new(CachedEditorState {
        doc: editor.text().into(),
        json: editor.to_json(),
        scroll_top: editor.scroller().scroll_top(),
    });
    ENTRIES.with_borrow_mut(|entries| entries.insert(key.clone(), Entry { source: stored_css, state: state.clone() }));
    store(key, &state);
}
