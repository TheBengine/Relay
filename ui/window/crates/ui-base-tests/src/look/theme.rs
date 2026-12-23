// SPDX-License-Identifier: AGPL-3.0-or-later

//! `oracle/look_theme.tsx` has the same functions for the present window.

use crate::log;
use js_sys::Array;
use std::rc::Rc;
use ui_base::accessibility::HdrDisplayMode;
use ui_base::theme::*;
use ui_base::utils::json;
use view::prelude::*;
use wasm_bindgen::prelude::wasm_bindgen;

const LOOK: &str = r#"{"theme":"dark","saturation":1,"dim":true,"font":16,"gutter":16,"spacing":16,"hdr":"full","media":"https://media.example/x/","trusted":[],"revision":0}"#;

rx::store!(fn given() -> Obs<Str> = Obs::new(LOOK.into()););

#[wasm_bindgen]
pub fn look(options: String) {
    given().set(options.into());
}

fn strings(value: Option<JsValue>) -> Option<Vec<String>> {
    let value: Array = value?.dyn_into().ok()?;
    Some(value.iter().filter_map(|one| one.as_string()).collect())
}

#[component]
pub fn ThemePage() -> Node {
    let look = json::parse(&given().get()).unwrap_or_default();
    let (text, flag) = (|name| json::text_field(&look, name).map(Str::from), |name| json::bool_field(&look, name) == Some(true));
    let number = |name| json::number_field(&look, name).unwrap_or_default();
    let theme = text("theme").unwrap_or_default();
    use_theme_css_variables(ThemeCssVariables {
        effective_theme: ThemeType::from_name(&theme).unwrap_or_default(),
        saturation_factor: number("saturation"),
        always_underline_links: flag("underline"),
        dim_strikethrough_text: flag("dim"),
        enable_text_selection: flag("select"),
        font_size: number("font"),
        message_gutter: number("gutter"),
        message_group_spacing: number("spacing"),
        hdr_display_mode: if text("hdr").is_some_and(|hdr| hdr == "full") { HdrDisplayMode::Full } else { HdrDisplayMode::Standard },
        instance_theme_color: text("color"),
    });
    use_instance_custom_css(text("instanceCss"), strings(json::field(&look, "origins")));
    use_custom_theme_style(CustomThemeStyle {
        enabled_theme_css: text("enabledCss"),
        custom_theme_css: text("css"),
        assets: use_memo((), Rc::default),
        revision: number("revision") as u32,
        media_endpoint: text("media").unwrap_or_default(),
        trusted_sites: strings(json::field(&look, "trusted")).unwrap_or_default().into_iter().map(Str::from).collect(),
        on_missing_references: use_latest(|names: Vec<Str>| log(format!("missing[{}]", names.join(",")))),
        on_blocked_url: use_latest(|url: Str| log(format!("blocked[{url}]"))),
        on_css_rejected: use_latest(|is: bool| log(format!("rejected[{is}]"))),
    });
    use_holiday_classes();
    jsx! { <i>{theme}</i> }
}

/// As the stub for `AttachmentUrlRefresher` in `oracle/look.stubs.mjs`.
#[wasm_bindgen]
pub fn refresh_as_stub() {
    refresh_attachment_urls_with(|url| async move {
        if url.contains("late") {
            std::future::pending::<()>().await;
        }
        if !url.contains("fresh") {
            return url;
        }
        let start = url.split('?').next().unwrap_or_default();
        format!("{start}?ex=ffffffff&is=00000001&hm={}", "a".repeat(64)).into()
    });
}

#[wasm_bindgen]
pub fn gate(css: &str, media: String, objects: Vec<String>, origins: Vec<String>, trusted: Vec<String>) -> String {
    let policy = ThemeCssGatePolicy {
        media_endpoint: media.into(),
        object_urls: objects,
        instance_origins: origins,
        trusted_sites: trusted.into_iter().map(Str::from).collect(),
    };
    let result = gate_theme_css(css, &policy);
    serde_json::to_string(&(result.css, result.rejected, result.blocked, result.blocked_sites, result.kept_media_urls)).unwrap_or_default()
}
#[wasm_bindgen]
pub fn site(value: &str) -> String {
    trustable_site_of(value).unwrap_or_default()
}
#[wasm_bindgen]
pub fn brand(color: &str, theme: &str, factor: f64) -> String {
    let theme = ThemeType::from_name(theme).unwrap_or_default();
    instance_brand_variables(color, theme, factor).map(|all| all.join("|")).unwrap_or_default()
}
#[wasm_bindgen]
pub fn holidays(at: f64) -> String {
    let date = js_sys::Date::new(&at.into());
    format!("{} {}", active_holiday_slugs(&date).join(","), milliseconds_until_next_local_midnight(&date))
}
#[wasm_bindgen]
pub fn css_tools(css: &str) -> String {
    let metadata = parse_theme_metadata(css, "Fallback");
    let problems: Vec<_> = find_missing_theme_css_references(css, &[])
        .into_iter()
        .map(|one| (one.is_asset, one.reference, one.from, one.to))
        .collect();
    let ThemeMetadata { name, description, author, version, tags } = &metadata;
    let header = upsert_theme_css_header(css, &metadata);
    serde_json::to_string(&(name, description, author, version, tags, header, problems)).unwrap_or_default()
}
/// The addresses of the font files asked for after each text.
#[wasm_bindgen]
pub fn fonts(language: &str, texts: Vec<String>) -> String {
    if let Some(root) = dom::document().document_element() {
        let _ = root.set_attribute("lang", language);
    }
    if let Some(language) = language.strip_prefix('+') {
        note_locale(language);
    }
    let seen = texts.iter().map(|text| {
        note_text(text);
        let links = dom::document().query_selector_all("head link[rel=stylesheet]").ok();
        let links = links.iter().flat_map(|links| (0..links.length()).filter_map(|at| links.item(at)));
        let names: Vec<String> = links.filter_map(|link| link.unchecked_into::<web::Element>().get_attribute("href")).collect();
        names.join(",")
    });
    seen.collect::<Vec<_>>().join("|")
}

/// One thing done to the stores, and what they say then.
#[wasm_bindgen]
pub async fn themes(step: String) -> String {
    let step: serde_json::Value = serde_json::from_str(&step).unwrap_or_default();
    let (text, flag) = (|name: &str| step.get(name).and_then(|value| value.as_str()), |name: &str| step.get(name).and_then(|value| value.as_bool()));
    let (profile, library) = (theme_profile(), theme_library());
    if flag("start") == Some(false) {
        return serde_json::to_string(&(theme().effective_theme().as_str(), profile.is_ready())).unwrap_or_default();
    }
    if flag("start").is_some() {
        save_synced_theme_with(|theme| account_theme().update_server_theme(Some(theme.as_str())));
        migrate_theme_profiles().await;
        library.init().await;
    }
    if step.get("server").is_some() {
        account_theme().update_server_theme(text("server"));
    }
    if let Some(theme) = text("pick").and_then(ThemeType::from_name) {
        set_theme_preference(theme);
    }
    if let Some(sync) = flag("sync") {
        set_sync_across_devices(sync);
    }
    if step.get("css").is_some() {
        set_custom_theme_css(text("css").map(|css| css.to_string().into()));
    }
    if let Some(id) = text("enable") {
        set_theme_enabled(id, true);
    }
    if let Some(id) = text("disable") {
        set_theme_enabled(id, false);
    }
    if let Some(id) = text("up") {
        move_enabled_theme(id, true);
    }
    if let Some(key) = text("remove") {
        host::storage::app().remove(key);
    }
    if let Some(value) = flag("sans") {
        windows_font().set_use_fluxer_sans(value);
    }
    let file = |content: &str, name: &str, kind: &str| {
        let options = web::BlobPropertyBag::new();
        options.set_type(kind);
        let parts = Array::of1(&content.into());
        let make = js_sys::Function::new_with_args("parts, name, options", "return new File(parts, name, options)");
        make.call3(&JsValue::NULL, &parts, &name.into(), &options).ok().map(|file| file.unchecked_into::<web::File>())
    };
    if let Some(css) = text("add") {
        let _ = library.import_css_files(file(css, text("file").unwrap_or_default(), "").into_iter().collect()).await;
    }
    if let Some(id) = text("copy") {
        library.duplicate_theme(id).await;
    }
    if let Some(id) = text("delete") {
        library.delete_theme(id).await;
    }
    if let Some(id) = text("rename") {
        library.update_theme_details(id, |theme| theme.name = "zz".into()).await;
    }
    let mut now: Vec<serde_json::Value> = Vec::new();
    if step.get("backup").is_some() {
        let _ = library.upload_assets(file("picture", "A.png", "image/png").into_iter().collect()).await;
        let payload = library.build_export_payload(&[]).await.ok();
        let backup = serde_json::to_string(&payload).unwrap_or_default();
        now.push(backup.clone().into());
        let _ = library.reset().await;
        let counts = library.import_export_payload(&backup).await.unwrap_or_default();
        now.push(serde_json::to_string(&counts).unwrap_or_default().into());
        let assets = library.assets();
        let assets = assets.iter().map(|asset| {
            format!("{} {} {} {}", asset.name, asset.mime_type, asset.size, asset.data.as_ref().map_or(0.0, |data| data.size()))
        });
        now.push(assets.collect::<Vec<_>>().join(",").into());
    }
    let sources = |theme: &Rc<ThemeLibraryTheme>| {
        let source = serde_json::to_value(theme.source).unwrap_or_default();
        format!("{}/{}/{}", theme.name, theme.file_name, source.as_str().unwrap_or_default())
    };
    let themes: Vec<String> = library.themes().iter().map(sources).collect();
    now.extend([
        theme().effective_theme().as_str().into(),
        profile.theme_preference().as_str().into(),
        account_theme().sync_across_devices().into(),
        serde_json::json!(profile.custom_theme_css()),
        serde_json::json!(profile.enabled_theme_ids()),
        serde_json::json!(profile.active_theme_css()),
        serde_json::json!(themes),
        windows_font().nagbar_dismissed().into(),
    ]);
    serde_json::to_string(&now).unwrap_or_default()
}

/// Every variable a theme can set.
#[wasm_bindgen]
pub fn variables() -> String {
    let all: Vec<_> = theme_variables()
        .iter()
        .filter(|one| theme_variable(one.name) == Some(one))
        .map(|one| [one.name, one.kind, one.group_id, one.group_label, one.source, one.dark, one.light])
        .collect();
    serde_json::to_string(&all).unwrap_or_default()
}
#[component]
pub fn ExistsPage() -> Node {
    let states = ["there", "gone"].map(|id| use_theme_exists(id, "https://media.example/x/"));
    let nowhere = use_theme_exists("there", "");
    jsx! { <i>{format!("{states:?} {nowhere:?}").to_lowercase()}</i> }
}
