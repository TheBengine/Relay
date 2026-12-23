// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/RuntimeDocumentBranding.ts

use super::runtime_config_snapshot::InstanceAppPublic;
use super::served_document_branding::get_served_document_branding;
use crate::slots;
use base::Str;
use view::{dom, wasm_bindgen::JsCast};
use web_sys::Element;

const LIGHT_SCHEME_MEDIA: &str = "(prefers-color-scheme: light)";
const DARK_SCHEME_MEDIA: &str = "(prefers-color-scheme: dark)";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DocumentFavicons {
    pub light: Option<Str>,
    pub dark: Option<Str>,
}

fn head_all(selector: &str) -> Vec<Element> {
    let Ok(found) = dom::document().query_selector_all(&format!("head > {selector}")) else { return Vec::new() };
    (0..found.length()).filter_map(|at| found.get(at)?.dyn_into().ok()).collect()
}
fn head_first(selector: &str) -> Option<Element> {
    head_all(selector).into_iter().next()
}
/// A failure would only mean that the tab keeps its icon.
fn set(element: &Element, name: &str, value: &str) {
    let _ = element.set_attribute(name, value);
}
fn unset(element: &Element, name: &str) {
    let _ = element.remove_attribute(name);
}
fn insert(element: &Element, before: Option<&Element>) {
    if let Some(head) = head_element() {
        let _ = head.insert_before(element, before.map(AsRef::as_ref));
    }
}
fn head_element() -> Option<Element> {
    dom::document().query_selector("head").ok().flatten()
}

/// `slot` is `light` or `dark`.
fn branded_icon(slot: &str) -> Option<Element> {
    head_first(&format!("link[rel=\"icon\"][data-fluxer-branding=\"{slot}\"]"))
}

fn set_icon(slot: &str, href: &str, media: Option<&str>) {
    let existing = branded_icon(slot);
    let is_new = existing.is_none();
    let Some(link) = existing.or_else(|| dom::document().create_element("link").ok()) else { return };
    set(&link, "rel", "icon");
    set(&link, "href", href);
    match media {
        None => unset(&link, "media"),
        Some(media) => set(&link, "media", media),
    }
    set(&link, "data-fluxer-branding", slot);
    if is_new {
        insert(&link, None);
    }
}

fn remove_icon(slot: &str) {
    if let Some(icon) = branded_icon(slot) {
        icon.remove();
    }
}

fn suspend_default_icons() {
    for link in head_all("link[rel=\"icon\"]:not([data-fluxer-branding])") {
        set(&link, "data-fluxer-default-rel", "icon");
        set(&link, "rel", "");
    }
}

fn restore_default_icons() {
    for link in head_all("link[data-fluxer-default-rel=\"icon\"]") {
        set(&link, "rel", "icon");
        unset(&link, "data-fluxer-default-rel");
    }
}

fn default_light_icon_href() -> Option<Str> {
    let links = head_all("link[data-fluxer-default-rel=\"icon\"]");
    let light = links.into_iter().find(|link| link.get_attribute("media").as_deref() != Some(DARK_SCHEME_MEDIA))?;
    light.get_attribute("href").map(Str::from)
}

fn apply_favicons(DocumentFavicons { light, dark }: DocumentFavicons) {
    if light.is_none() && dark.is_none() {
        remove_icon("light");
        remove_icon("dark");
        restore_default_icons();
        return;
    }
    suspend_default_icons();
    match light.or_else(default_light_icon_href) {
        None => remove_icon("light"),
        Some(href) => set_icon("light", &href, dark.as_ref().map(|_| LIGHT_SCHEME_MEDIA)),
    }
    let Some(dark) = dark else { return remove_icon("dark") };
    set_icon("dark", &dark, Some(DARK_SCHEME_MEDIA));
    if let (Some(light), Some(dark)) = (branded_icon("light"), branded_icon("dark")) {
        insert(&dark, Some(&light));
    }
}

/// The icon that the browser shows now, for the badge that is painted on it.
pub fn find_active_icon_link() -> Option<Element> {
    head_all("link").into_iter().rev().find(|link| {
        let rel = link.get_attribute("rel").unwrap_or_default().to_lowercase();
        let media = link.get_attribute("media").unwrap_or_default();
        let matches = || dom::window().match_media(&media).ok().flatten().is_none_or(|query| query.matches());
        rel.split_whitespace().any(|word| word == "icon") && (media.is_empty() || matches())
    })
}

fn branded_meta(name: &str) -> Option<Element> {
    head_first(&format!("meta[name=\"{name}\"][data-fluxer-branding=\"true\"]"))
}

fn set_meta(name: &str, content: &str) {
    let existing = branded_meta(name);
    let is_new = existing.is_none();
    let Some(meta) = existing.or_else(|| dom::document().create_element("meta").ok()) else { return };
    set(&meta, "name", name);
    set(&meta, "content", content);
    set(&meta, "data-fluxer-branding", "true");
    if is_new {
        insert(&meta, head_first(&format!("meta[name=\"{name}\"]")).as_ref());
    }
}

fn remove_meta(name: &str) {
    if let Some(meta) = branded_meta(name) {
        meta.remove();
    }
}

/// The frame of the browser takes the colour of the page.
pub fn sync_theme_color_meta() {
    let Some(meta) = head_first("meta[name=\"theme-color\"]:not([data-fluxer-branding])") else { return };
    let root = dom::document().document_element();
    let style = root.and_then(|root| dom::window().get_computed_style(&root).ok().flatten());
    if let Some(color) = style.and_then(|style| style.get_property_value("background-color").ok()) {
        set(&meta, "content", &color);
    }
}

pub fn get_document_favicons(app_public: Option<&InstanceAppPublic>) -> DocumentFavicons {
    let Some(branding) = app_public.map(|app_public| &app_public.branding) else { return DocumentFavicons::default() };
    DocumentFavicons {
        light: branding.favicon_url.clone().or_else(|| branding.icon_url.clone()),
        dark: branding.favicon_dark_url.clone(),
    }
}

pub fn apply_runtime_document_branding(app_public: &InstanceAppPublic) {
    let product_name = &app_public.branding.product_name;
    slots::DOCUMENT_TITLE_PRODUCT_NAME.call(product_name.clone());
    set_meta("application-name", product_name);
    set_meta("apple-mobile-web-app-title", product_name);
    apply_favicons(get_document_favicons(Some(app_public)));
    remove_meta("theme-color");
}

pub fn apply_served_document_branding() {
    slots::DOCUMENT_TITLE_PRODUCT_NAME.call(get_served_document_branding().product_name);
    for name in ["application-name", "apple-mobile-web-app-title", "theme-color"] {
        remove_meta(name);
    }
    apply_favicons(DocumentFavicons::default());
}
