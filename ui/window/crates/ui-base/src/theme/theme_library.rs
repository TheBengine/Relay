// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/state/ThemeLibrary.ts, without files and folders that only a desktop program can watch

use super::theme_css_utils::{parse_theme_metadata, ThemeMetadata};
use super::theme_library_db::{self as db, js, Failure};
use super::theme_profile::ThemePreview;
use crate::utils::js::trim;
use host::storage::{app, keys};
use serde::{Deserialize, Serialize, Serializer};
use std::cell::Cell;
use std::rc::Rc;
use view::js_sys::{Array, Date, JsString, Object};
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeSource {
    QuickCss,
    CssFile,
    DesktopDirectory,
    SharedTheme,
    Import,
}

/// `1700000000000`, not `1700000000000.0`.
fn as_number<S: Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    if value.fract() == 0.0 && value.abs() < 9e15 {
        serializer.serialize_i64(*value as i64)
    } else {
        serializer.serialize_f64(*value)
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeLibraryTheme {
    pub id: Str,
    pub name: Str,
    pub description: Str,
    pub author: Str,
    pub version: Str,
    pub tags: Vec<Str>,
    pub css: Str,
    pub file_name: Str,
    pub source: ThemeSource,
    /// The file it follows in the desktop program; kept for that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked_path: Option<Str>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_path: Option<Str>,
    #[serde(serialize_with = "as_number")]
    pub created_at: f64,
    #[serde(serialize_with = "as_number")]
    pub updated_at: f64,
}

impl ThemeLibraryTheme {
    pub fn from_css(css: &str, file_name: &str, source: ThemeSource) -> Self {
        let ThemeMetadata { name, description, author, version, tags } =
            parse_theme_metadata(css, &fallback_theme_name(file_name));
        let now = Date::now();
        Self {
            id: new_id("theme"),
            name,
            description,
            author,
            version,
            tags,
            css: css.to_string().into(),
            file_name: sanitize_file_name(file_name).into(),
            source,
            linked_path: None,
            folder_path: None,
            created_at: now,
            updated_at: now,
        }
    }
    pub fn label(&self) -> &Str {
        if self.name.is_empty() { &self.file_name } else { &self.name }
    }
}

/// A picture or font that themes may use: `fluxer-theme-asset("name")`.
#[derive(Clone, PartialEq, Debug)]
pub struct ThemeLibraryAsset {
    pub id: Str,
    pub name: Str,
    pub mime_type: Str,
    pub size: f64,
    pub data: Option<web::Blob>,
    pub desktop_path: Option<Str>,
    pub created_at: f64,
    pub updated_at: f64,
}

/// What stands in the file of a backup. Written with `serde_json::to_string`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeExportPayload {
    version: u32,
    exported_at: String,
    themes: Vec<ExportedTheme>,
    assets: Vec<ExportedAsset>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportedTheme {
    id: Str,
    name: Str,
    description: Str,
    author: Str,
    version: Str,
    tags: Vec<Str>,
    css: Str,
    file_name: Str,
    #[serde(serialize_with = "as_number")]
    created_at: f64,
    #[serde(serialize_with = "as_number")]
    updated_at: f64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportedAsset {
    id: Str,
    name: Str,
    mime_type: Str,
    #[serde(serialize_with = "as_number")]
    size: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    data_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    desktop_path: Option<Str>,
    #[serde(serialize_with = "as_number")]
    created_at: f64,
    #[serde(serialize_with = "as_number")]
    updated_at: f64,
}

fn new_id(prefix: &str) -> Str {
    let uuid = dom::window().crypto().map(|crypto| String::from(crypto.random_uuid()));
    let id = uuid.unwrap_or_else(|_| format!("{:x}-{:x}", Date::now() as u64, (view::js_sys::Math::random() * 1e15) as u64));
    format!("{prefix}-{id}").into()
}

fn sanitize_file_name(name: &str) -> String {
    let mut out = String::new();
    let mut before = false;
    for c in trim(name).chars() {
        let bad = matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|');
        if !bad {
            out.push(c);
        } else if !before {
            out.push('-');
        }
        before = bad;
    }
    if out.is_empty() { "theme.css".into() } else { out }
}

/// The name without `.css`, in any case of its letters.
fn without_css(name: &str) -> Option<&str> {
    let at = name.len().checked_sub(4)?;
    name.get(at..).filter(|end| end.eq_ignore_ascii_case(".css")).and(name.get(..at))
}
fn fallback_theme_name(file_name: &str) -> String {
    let name = without_css(file_name).unwrap_or(file_name).replace(['-', '_'], " ");
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = name.chars();
    chars.next().map_or(String::new(), |first| first.to_uppercase().chain(chars).collect())
}

fn compare(a: &str, b: &str) -> std::cmp::Ordering {
    JsString::from(a).locale_compare(b, &Array::new(), &Object::new()).cmp(&0)
}
fn sort_themes(themes: &mut [Rc<ThemeLibraryTheme>]) {
    themes.sort_by_cached_key(|theme| SortKey(format!("{}\0{}", theme.name.to_lowercase(), theme.updated_at)));
}
fn sort_assets(assets: &mut [ThemeLibraryAsset]) {
    assets.sort_by(|a, b| compare(&a.name, &b.name));
}
struct SortKey(String);
impl PartialEq for SortKey {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
impl Eq for SortKey {}
impl PartialOrd for SortKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for SortKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        compare(&self.0, &other.0)
    }
}

rx::store! {
    /// The user's own themes and what they use. Call `theme_library().init().await` before showing or using them.
    pub fn theme_library() -> ThemeLibrary = ThemeLibrary {
        themes: Obs::default(),
        assets: Obs::default(),
        account_enabled_ids: Obs::new(db::account_enabled_theme_ids()),
        hydrated: Obs::new(false),
        load_failed: Obs::new(false),
        busy: Obs::new(false),
        revision: Obs::new(0),
        generation: Cell::new(0),
    };
}

pub struct ThemeLibrary {
    themes: Obs<Rc<Vec<Rc<ThemeLibraryTheme>>>>,
    assets: Obs<Rc<Vec<ThemeLibraryAsset>>>,
    account_enabled_ids: Obs<Vec<Str>>,
    hydrated: Obs<bool>,
    load_failed: Obs<bool>,
    busy: Obs<bool>,
    revision: Obs<u32>,
    generation: Cell<u32>,
}

/// While it lives the library is busy.
struct Busy(&'static ThemeLibrary);
impl Drop for Busy {
    fn drop(&mut self) {
        rx::batch(|| {
            self.0.busy.set(false);
            self.0.revision.update(|revision| *revision += 1);
        });
    }
}

impl ThemeLibrary {
    pub fn themes(&self) -> Rc<Vec<Rc<ThemeLibraryTheme>>> {
        self.themes.get()
    }
    pub fn theme(&self, id: &str) -> Option<Rc<ThemeLibraryTheme>> {
        self.themes.with(|themes| themes.iter().find(|theme| *theme.id == *id).cloned())
    }
    pub fn assets(&self) -> Rc<Vec<ThemeLibraryAsset>> {
        self.assets.get()
    }
    pub fn is_hydrated(&self) -> bool {
        self.hydrated.get()
    }
    pub fn load_failed(&self) -> bool {
        self.load_failed.get()
    }
    pub fn is_busy(&self) -> bool {
        self.busy.get()
    }
    pub fn revision(&self) -> u32 {
        self.revision.get()
    }
    /// Of the themes that are there, in the order in which their CSS counts.
    pub fn enabled_ids(&self) -> Vec<Str> {
        let ids = self.account_enabled_ids.get();
        self.themes.with(|themes| ids.into_iter().filter(|id| themes.iter().any(|theme| theme.id == *id)).collect())
    }
    pub fn theme_css_for(&self, ids: &[Str], preview: Option<&ThemePreview>) -> Str {
        let css = ids.iter().map(|id| match preview.filter(|preview| preview.id == *id) {
            Some(preview) => preview.css.clone(),
            None => self.theme(id).map(|theme| theme.css.clone()).unwrap_or_default(),
        });
        let css: Vec<String> = css.map(|css| trim(&css).to_string()).filter(|css| !css.is_empty()).collect();
        css.join("\n\n").into()
    }

    /// Reads the library the first time; later calls do nothing.
    pub async fn init(&'static self) {
        if self.generation.get() == 0 {
            app()
                .on_change(|change| {
                    let own = [
                        keys::THEME_LIBRARY_THEMES,
                        keys::THEME_LIBRARY_LOCAL_FILES,
                        keys::THEME_LIBRARY_ENABLED_IDS,
                        keys::THEME_LIBRARY_FOLDERS,
                    ];
                    if change.external && change.key.as_deref().is_none_or(|key| own.contains(&key)) {
                        view::spawn(theme_library().reload());
                    }
                })
                .forever();
            self.reload().await;
        }
    }
    pub async fn reload(&'static self) {
        let generation = self.generation.get() + 1;
        self.generation.set(generation);
        let mut themes = db::list_themes().await;
        let assets = db::list_assets().await;
        if generation != self.generation.get() {
            return;
        }
        rx::batch(|| match assets {
            Ok(mut assets) => {
                sort_themes(&mut themes);
                sort_assets(&mut assets);
                self.themes.set(Rc::new(themes));
                self.assets.set(Rc::new(assets));
                self.hydrated.set(true);
                self.load_failed.set(false);
                self.revision.update(|revision| *revision += 1);
            }
            Err(error) => {
                web::console::error_2(&"[ThemeLibrary] Failed to hydrate theme library".into(), &error);
                self.load_failed.set(true);
            }
        });
    }

    fn start(&'static self) -> Busy {
        self.busy.set(true);
        Busy(self)
    }
    async fn commit(&'static self, upserts: Vec<Rc<ThemeLibraryTheme>>, removed: &[&str]) {
        db::change_themes(&upserts, removed).await;
        let mut themes = (*self.themes.get_untracked()).clone();
        themes.retain(|theme| !removed.contains(&&*theme.id) && !upserts.iter().any(|new| new.id == theme.id));
        themes.extend(upserts);
        sort_themes(&mut themes);
        self.themes.set(Rc::new(themes));
    }

    /// Adds it, or puts it in the place of the one with its id.
    pub async fn save_theme(&'static self, theme: ThemeLibraryTheme) {
        let _busy = self.start();
        self.commit(vec![Rc::new(theme)], &[]).await;
    }
    /// `updateThemeDetails(id, |theme| theme.name = "...".into())`
    pub async fn update_theme_details(&'static self, id: &str, change: impl FnOnce(&mut ThemeLibraryTheme)) {
        if let Some(theme) = untracked(|| self.theme(id)) {
            let mut theme = (*theme).clone();
            change(&mut theme);
            theme.updated_at = Date::now();
            self.save_theme(theme).await;
        }
    }
    pub async fn duplicate_theme(&'static self, id: &str) -> Option<Str> {
        let theme = untracked(|| self.theme(id))?;
        let copy = without_css(&theme.file_name).map(|name| format!("{name}-copy.css"));
        let now = Date::now();
        let theme = ThemeLibraryTheme {
            id: new_id("theme"),
            name: format!("{} Copy", theme.name).into(),
            file_name: sanitize_file_name(copy.as_deref().unwrap_or(&theme.file_name)).into(),
            source: ThemeSource::Import,
            linked_path: None,
            folder_path: None,
            created_at: now,
            updated_at: now,
            ..(*theme).clone()
        };
        let id = theme.id.clone();
        self.save_theme(theme).await;
        Some(id)
    }
    pub async fn delete_theme(&'static self, id: &str) {
        let _busy = self.start();
        self.commit(Vec::new(), &[id]).await;
    }
    /// Answers the ids of the new themes; files that are not `.css` are left out.
    pub async fn import_css_files(&'static self, files: Vec<web::File>) -> Result<Vec<Str>, Failure> {
        let _busy = self.start();
        let mut imported = Vec::new();
        for file in files.iter().filter(|file| without_css(&file.name()).is_some()) {
            let css = js::blob_text(file).await?.as_string().unwrap_or_default();
            imported.push(Rc::new(ThemeLibraryTheme::from_css(&css, &file.name(), ThemeSource::CssFile)));
        }
        let ids = imported.iter().map(|theme| theme.id.clone()).collect();
        self.commit(imported, &[]).await;
        Ok(ids)
    }

    pub fn load_account_enabled_ids(&self) {
        self.account_enabled_ids.set(db::account_enabled_theme_ids());
    }
    fn write_enabled_ids(&'static self, ids: Vec<Str>) {
        let _busy = self.start();
        db::set_account_enabled_theme_ids(&ids);
        self.account_enabled_ids.set(ids);
    }
    pub fn set_theme_enabled(&'static self, id: &str, enabled: bool) {
        let mut ids = self.account_enabled_ids.get_untracked();
        ids.retain(|known| **known != *id);
        if enabled {
            ids.push(id.to_string().into());
        }
        self.write_enabled_ids(ids);
    }
    pub fn move_enabled_theme(&'static self, id: &str, up: bool) {
        let shown = untracked(|| self.enabled_ids());
        let at = shown.iter().position(|known| **known == *id);
        let to = at.and_then(|at| if up { at.checked_sub(1) } else { Some(at + 1) });
        let Some(neighbor) = to.and_then(|to| shown.get(to)) else { return };
        let mut ids = self.account_enabled_ids.get_untracked();
        for known in &mut ids {
            if **known == *id {
                *known = neighbor.clone();
            } else if known == neighbor {
                *known = id.to_string().into();
            }
        }
        self.write_enabled_ids(ids);
    }

    fn add_assets(&self, new: Vec<ThemeLibraryAsset>) {
        let mut assets = (*self.assets.get_untracked()).clone();
        assets.extend(new);
        sort_assets(&mut assets);
        self.assets.set(Rc::new(assets));
    }
    pub async fn upload_assets(&'static self, files: Vec<web::File>) -> Result<(), Failure> {
        let _busy = self.start();
        let mut assets = Vec::new();
        for file in files {
            let (now, kind) = (Date::now(), file.type_());
            let asset = ThemeLibraryAsset {
                id: new_id("asset"),
                name: file.name().into(),
                mime_type: if kind.is_empty() { "application/octet-stream".into() } else { kind.into() },
                size: file.size(),
                data: Some(file.into()),
                desktop_path: None,
                created_at: now,
                updated_at: now,
            };
            db::save_asset(&asset).await?;
            assets.push(asset);
        }
        self.add_assets(assets);
        Ok(())
    }
    pub async fn delete_asset(&'static self, id: &str) -> Result<(), Failure> {
        let _busy = self.start();
        db::delete_asset(id).await?;
        let mut assets = (*self.assets.get_untracked()).clone();
        assets.retain(|asset| *asset.id != *id);
        self.assets.set(Rc::new(assets));
        Ok(())
    }
    pub async fn reset(&'static self) -> Result<(), Failure> {
        let _busy = self.start();
        db::clear().await?;
        rx::batch(|| {
            self.themes.set(Rc::default());
            self.assets.set(Rc::default());
        });
        Ok(())
    }

    /// All themes, or those with these ids, and every file.
    pub async fn build_export_payload(&self, ids: &[Str]) -> Result<ThemeExportPayload, Failure> {
        let (themes, all_assets) = (self.themes.get_untracked(), self.assets.get_untracked());
        let mut assets = Vec::new();
        for asset in all_assets.iter() {
            let data_url = match &asset.data {
                Some(data) => js::blob_to_data_url(data).await?.as_string(),
                None => None,
            };
            assets.push(ExportedAsset {
                id: asset.id.clone(),
                name: asset.name.clone(),
                mime_type: asset.mime_type.clone(),
                size: asset.size,
                data_url,
                desktop_path: asset.desktop_path.clone(),
                created_at: asset.created_at,
                updated_at: asset.updated_at,
            });
        }
        let chosen = themes.iter().filter(|theme| ids.is_empty() || ids.contains(&theme.id));
        let exported = |theme: &Rc<ThemeLibraryTheme>| {
            let ThemeLibraryTheme { id, name, description, author, version, tags, css, file_name, .. } =
                (**theme).clone();
            let (created_at, updated_at) = (theme.created_at, theme.updated_at);
            ExportedTheme { id, name, description, author, version, tags, css, file_name, created_at, updated_at }
        };
        Ok(ThemeExportPayload {
            version: 1,
            exported_at: Date::new_0().to_iso_string().into(),
            themes: chosen.map(exported).collect(),
            assets,
        })
    }

    /// Takes the text of a backup and answers how many themes and files were in it.
    pub async fn import_export_payload(&'static self, text: &str) -> Result<(usize, usize), Failure> {
        let unsupported = || JsValue::from(view::js_sys::Error::new("Unsupported theme library export"));
        let payload: serde_json::Value = serde_json::from_str(text).map_err(|_| unsupported())?;
        let themes = payload.get("themes").and_then(|themes| themes.as_array());
        let themes = themes.filter(|_| payload.get("version").and_then(|version| version.as_f64()) == Some(1.0));
        let themes = themes.ok_or_else(unsupported)?;
        let _busy = self.start();
        let mut imported = Vec::new();
        for item in themes {
            let text = |name: &str| item.get(name).and_then(|value| value.as_str());
            let Some(css) = text("css") else { continue };
            let file_name = text("fileName").unwrap_or("imported-theme.css");
            let mut theme = ThemeLibraryTheme::from_css(css, file_name, ThemeSource::Import);
            let own = |name: &str, field: &mut Str| {
                if let Some(value) = text(name) {
                    *field = value.to_string().into();
                }
            };
            if let Some(name) = text("name").map(trim).filter(|name| !name.is_empty()) {
                theme.name = name.to_string().into();
            }
            own("description", &mut theme.description);
            own("author", &mut theme.author);
            own("version", &mut theme.version);
            if let Some(tags) = item.get("tags").and_then(|tags| tags.as_array()) {
                theme.tags = tags.iter().filter_map(|tag| tag.as_str()).map(|tag| tag.to_string().into()).collect();
            }
            for (name, field) in [("createdAt", &mut theme.created_at), ("updatedAt", &mut theme.updated_at)] {
                *field = item.get(name).and_then(|value| value.as_f64()).unwrap_or(*field);
            }
            imported.push(Rc::new(theme));
        }
        let theme_count = imported.len();
        let mut assets = Vec::new();
        for item in payload.get("assets").and_then(|assets| assets.as_array()).into_iter().flatten() {
            let text = |name: &str| item.get(name).and_then(|value| value.as_str());
            let number = |name: &str| item.get(name).and_then(|value| value.as_f64());
            let (Some(name), Some(mime_type)) = (text("name"), text("mimeType")) else { continue };
            let data = match text("dataUrl").filter(|url| url.starts_with("data:")) {
                Some(url) => Some(js::data_url_to_blob(url).await?.unchecked_into::<web::Blob>()),
                None => None,
            };
            let now = Date::now();
            let asset = ThemeLibraryAsset {
                id: new_id("asset"),
                name: name.to_string().into(),
                mime_type: mime_type.to_string().into(),
                size: number("size").unwrap_or_else(|| data.as_ref().map_or(0.0, |data| data.size())),
                data,
                desktop_path: text("desktopPath").map(|path| path.to_string().into()),
                created_at: number("createdAt").unwrap_or(now),
                updated_at: number("updatedAt").unwrap_or(now),
            };
            db::save_asset(&asset).await?;
            assets.push(asset);
        }
        let asset_count = assets.len();
        self.commit(imported, &[]).await;
        self.add_assets(assets);
        Ok((theme_count, asset_count))
    }
}
