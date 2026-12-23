// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/utils/ThemeLibraryDb.ts

//! The user's own themes stand in the window's storage, their pictures and fonts in a database of their own.

use super::theme_library::{ThemeLibraryAsset, ThemeLibraryTheme};
use crate::utils::json;
use host::storage::{app, keys};
use std::collections::BTreeSet;
use std::rc::Rc;
use view::js_sys::{Array, Object, Reflect};
use view::prelude::*;
use wasm_bindgen::prelude::wasm_bindgen;

/// What the browser said when its database did not work.
pub type Failure = JsValue;

pub(super) mod js {
    use super::*;
    #[wasm_bindgen(module = "/src/theme/theme_library_db.js")]
    extern "C" {
        #[wasm_bindgen(catch)]
        pub async fn legacy() -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn assets() -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn put_asset(asset: &JsValue) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn delete_asset(id: &str) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn clear_assets() -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn blob_to_data_url(blob: &web::Blob) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn data_url_to_blob(url: &str) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn blob_text(blob: &web::Blob) -> Result<JsValue, JsValue>;
    }
}

/// The entries that are what they should be.
fn read_list<T: serde::de::DeserializeOwned>(raw: &str) -> Vec<T> {
    let all: Vec<serde_json::Value> = serde_json::from_str(raw).unwrap_or_default();
    all.into_iter().filter_map(|one| serde_json::from_value(one).ok()).collect()
}
fn stored_list<T: serde::de::DeserializeOwned>(key: &str) -> Vec<T> {
    app().get(key).map(|raw| read_list(&raw)).unwrap_or_default()
}

async fn ensure_migrated() {
    if app().get(keys::THEME_LIBRARY_MIGRATED).as_deref() == Some("1") {
        return;
    }
    if let Ok(found) = js::legacy().await {
        // Another call may have been quicker.
        if app().get(keys::THEME_LIBRARY_MIGRATED).as_deref() == Some("1") {
            return;
        }
        let found: Array = found.unchecked_into();
        let text = |n| found.get(n).as_string().unwrap_or_default();
        let themes: Vec<ThemeLibraryTheme> = read_list(&text(0));
        if !themes.is_empty() {
            app().set_json(keys::THEME_LIBRARY_THEMES, &themes);
        }
        for (n, key) in [(1, keys::THEME_LIBRARY_LOCAL_FILES), (2, keys::THEME_LIBRARY_ENABLED_IDS)] {
            if text(n) != "[]" {
                app().set(key, text(n));
            }
        }
    }
    app().set(keys::THEME_LIBRARY_MIGRATED, "1");
}

pub async fn list_themes() -> Vec<Rc<ThemeLibraryTheme>> {
    ensure_migrated().await;
    stored_list(keys::THEME_LIBRARY_THEMES)
}

/// Puts these behind the others, in place of those with the same ids, and takes the removed ones away.
pub async fn change_themes(upserts: &[Rc<ThemeLibraryTheme>], removed: &[&str]) {
    ensure_migrated().await;
    let gone: BTreeSet<&str> = upserts.iter().map(|theme| &*theme.id).chain(removed.iter().copied()).collect();
    let mut themes: Vec<Rc<ThemeLibraryTheme>> = stored_list(keys::THEME_LIBRARY_THEMES);
    themes.retain(|theme| !gone.contains(&*theme.id));
    themes.extend(upserts.iter().cloned());
    app().set_json(keys::THEME_LIBRARY_THEMES, &themes);
}

/// Those of the desktop program; an account takes them over once.
pub async fn enabled_theme_ids() -> Vec<Str> {
    ensure_migrated().await;
    stored_list(keys::THEME_LIBRARY_ENABLED_IDS)
}
pub fn account_enabled_theme_ids() -> Vec<Str> {
    stored_list(keys::THEME_LIBRARY_ACCOUNT_ENABLED_IDS)
}
pub fn set_account_enabled_theme_ids(ids: &[Str]) {
    app().set_json(keys::THEME_LIBRARY_ACCOUNT_ENABLED_IDS, ids);
}

pub async fn clear() -> Result<(), Failure> {
    let names = [
        keys::THEME_LIBRARY_THEMES,
        keys::THEME_LIBRARY_LOCAL_FILES,
        keys::THEME_LIBRARY_ENABLED_IDS,
        keys::THEME_LIBRARY_FOLDERS,
    ];
    names.iter().for_each(|key| app().remove(key));
    js::clear_assets().await.map(drop)
}

fn read_asset(value: &JsValue) -> Option<ThemeLibraryAsset> {
    let data = json::field(value, "data");
    let path = json::field(value, "desktopPath");
    let (blob, desktop_path) =
        (data.as_ref().and_then(|data| data.dyn_ref::<web::Blob>()), path.as_ref().and_then(JsValue::as_string));
    if blob.is_some() != data.is_some() || desktop_path.is_some() != path.is_some() {
        return None;
    }
    Some(ThemeLibraryAsset {
        id: json::text_field(value, "id")?.into(),
        name: json::text_field(value, "name")?.into(),
        mime_type: json::text_field(value, "mimeType")?.into(),
        size: json::number_field(value, "size")?,
        data: blob.cloned(),
        desktop_path: desktop_path.map(Str::from),
        created_at: json::number_field(value, "createdAt")?,
        updated_at: json::number_field(value, "updatedAt")?,
    })
}

pub async fn list_assets() -> Result<Vec<ThemeLibraryAsset>, Failure> {
    let all: Array = js::assets().await?.unchecked_into();
    Ok(all.iter().filter_map(|value| read_asset(&value)).collect())
}
pub async fn save_asset(asset: &ThemeLibraryAsset) -> Result<(), Failure> {
    let value = Object::new();
    let fields: [(&str, JsValue); 8] = [
        ("id", asset.id.as_str().into()),
        ("name", asset.name.as_str().into()),
        ("mimeType", asset.mime_type.as_str().into()),
        ("size", asset.size.into()),
        ("data", asset.data.clone().into()),
        ("desktopPath", asset.desktop_path.as_deref().into()),
        ("createdAt", asset.created_at.into()),
        ("updatedAt", asset.updated_at.into()),
    ];
    for (name, field) in fields.iter().filter(|(_, field)| !field.is_undefined()) {
        Reflect::set(&value, &(*name).into(), field)?;
    }
    js::put_asset(&value).await.map(drop)
}
pub async fn delete_asset(id: &str) -> Result<(), Failure> {
    js::delete_asset(id).await.map(drop)
}
