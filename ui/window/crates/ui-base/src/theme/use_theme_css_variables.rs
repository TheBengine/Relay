// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/hooks/useThemeCssVariables.ts

use super::account_theme::ThemeType;
use super::instance_brand_colors::{instance_brand_variables, INSTANCE_BRAND_VARIABLES};
use super::rem_from_px;
use super::theme::theme;
use crate::accessibility::{accessibility, HdrDisplayMode};
use crate::utils::json;
use host::storage::raw;
use view::js_sys::{Object, Reflect};
use view::prelude::*;

const SERVED_THEME_COLOR_STYLE_ID: &str = "fluxer-instance-theme-color";
const MESSAGE_LAYOUT_STYLE_ID: &str = "fluxer-message-layout-variables";
const INSTANCE_BRAND_PREBOOT_KEY: &str = "fluxer:instance-brand:preboot";
const SATURATION_PREBOOT_KEY: &str = "fluxer:accessibility:saturation-preboot";

#[derive(Clone, PartialEq, Debug)]
pub struct ThemeCssVariables {
    pub effective_theme: ThemeType,
    pub saturation_factor: f64,
    pub always_underline_links: bool,
    pub dim_strikethrough_text: bool,
    pub enable_text_selection: bool,
    pub font_size: f64,
    pub message_gutter: f64,
    pub message_group_spacing: f64,
    pub hdr_display_mode: HdrDisplayMode,
    /// `#0a1b2c`: the colour that the instance chose for itself.
    pub instance_theme_color: Option<Str>,
}

impl ThemeCssVariables {
    /// What `App.tsx` gives: the sign-in pages are always dark, all else is as the user set it.
    pub fn of_settings(auth_layout: bool, message_display_compact: bool, instance_theme_color: Option<Str>) -> Self {
        let settings = accessibility();
        Self {
            effective_theme: if auth_layout { ThemeType::Dark } else { theme().effective_theme() },
            saturation_factor: settings.saturation_factor(),
            always_underline_links: settings.always_underline_links(),
            dim_strikethrough_text: settings.dim_strikethrough_text(),
            enable_text_selection: settings.text_selection_enabled(),
            font_size: settings.font_size(),
            message_gutter: settings.message_gutter(),
            message_group_spacing: settings.message_group_spacing_value(message_display_compact),
            hdr_display_mode: settings.hdr_display_mode(),
            instance_theme_color,
        }
    }
}

pub(super) fn head() -> Option<web::Element> {
    dom::document().query_selector("head").ok().flatten()
}
fn root() -> Option<HtmlElement> {
    dom::document().document_element()?.dyn_into().ok()
}

/// `syncThemeColorMeta` of `RuntimeDocumentBranding.ts`: the colour of the browser's own frame.
pub(super) fn sync_theme_color_meta() {
    let find = || dom::document().query_selector(r#"head meta[name="theme-color"]:not([data-fluxer-branding])"#).ok()?;
    let color = || {
        let style = dom::window().get_computed_style(&dom::document().document_element()?).ok()??;
        style.get_property_value("background-color").ok()
    };
    if let (Some(meta), Some(color)) = (find(), color()) {
        let _ = meta.set_attribute("content", &color);
    }
}

fn remove_theme_classes(root: &HtmlElement, but: &str) {
    let classes = root.class_list();
    let names: Vec<String> = (0..classes.length()).filter_map(|at| classes.item(at)).collect();
    for name in names.iter().filter(|name| name.starts_with("theme-") && *name != but) {
        let _ = classes.remove_1(name);
    }
}

fn write_message_layout_style(options: &ThemeCssVariables) {
    let document = dom::document();
    let existing = document.get_element_by_id(MESSAGE_LAYOUT_STYLE_ID);
    let Some(style) = existing.clone().or_else(|| document.create_element("style").ok()) else { return };
    style.set_id(MESSAGE_LAYOUT_STYLE_ID);
    style.set_text_content(Some(&format!(
        ":root {{ --font-size: {}; --chat-horizontal-padding: {}; --message-group-spacing: {}; }}",
        rem_from_px(options.font_size),
        rem_from_px(options.message_gutter),
        rem_from_px(options.message_group_spacing)
    )));
    if let (None, Some(head)) = (existing, head()) {
        let _ = head.insert_before(&style, head.first_child().as_ref());
    }
}

/// Added to what is kept for the page's start, unless that is of another colour.
fn save_instance_brand_colors(color: &str, saturation_factor: f64, theme: ThemeType, variables: &[String; 13]) {
    let saved = raw::get(INSTANCE_BRAND_PREBOOT_KEY).and_then(|text| json::parse(&text));
    let same = saved.filter(|saved| {
        json::text_field(saved, "c").as_deref() == Some(color)
            && json::number_field(saved, "s") == Some(saturation_factor)
    });
    let themes = same.and_then(|saved| json::field(&saved, "v")).filter(JsValue::is_object);
    let themes = themes.unwrap_or_else(|| Object::new().into());
    let (own, next) = (Object::new(), Object::new());
    let put = |on: &JsValue, name: &str, value: &JsValue| {
        let _ = Reflect::set(on, &name.into(), value);
    };
    for (name, value) in INSTANCE_BRAND_VARIABLES.iter().zip(variables) {
        put(&own, name, &value.as_str().into());
    }
    put(&themes, theme.as_str(), &own);
    put(&next, "c", &color.into());
    put(&next, "s", &saturation_factor.into());
    put(&next, "v", &themes);
    raw::set(INSTANCE_BRAND_PREBOOT_KEY, Some(&json::stringify(&next)));
}

fn apply(options: &ThemeCssVariables) {
    let Some(root) = root() else { return };
    let theme_class = format!("theme-{}", options.effective_theme.as_str());
    remove_theme_classes(&root, &theme_class);
    let _ = root.class_list().add_1(&theme_class);
    let style = root.style();
    let set = |name: &str, value: &str| {
        let _ = style.set_property(name, value);
    };
    let set_if = |on: bool, name: &str, value: &str| {
        let _ = if on { style.set_property(name, value) } else { style.remove_property(name).map(drop) };
    };
    let saturation = options.saturation_factor.to_string();
    set("--saturation-factor", &saturation);
    raw::set(SATURATION_PREBOOT_KEY, Some(&*saturation).filter(|_| options.saturation_factor != 1.0));
    set("--user-select", if options.enable_text_selection { "auto" } else { "none" });
    write_message_layout_style(options);
    set("dynamic-range-limit", if options.hdr_display_mode == HdrDisplayMode::Full { "high" } else { "standard" });
    set_if(options.always_underline_links, "--link-decoration", "underline");
    let dimmed = "color-mix(in srgb, currentColor 55%, transparent)";
    set_if(options.dim_strikethrough_text, "--markup-strikethrough-color", dimmed);
}

fn apply_brand(color: Option<Str>, theme: ThemeType, saturation_factor: f64) -> Cleanup {
    if let Some(served) = dom::document().get_element_by_id(SERVED_THEME_COLOR_STYLE_ID) {
        served.remove();
    }
    let found = color.and_then(|color| Some((instance_brand_variables(&color, theme, saturation_factor)?, color)));
    let (Some((variables, color)), Some(root)) = (found, root()) else {
        if raw::get(INSTANCE_BRAND_PREBOOT_KEY).is_some() {
            raw::set(INSTANCE_BRAND_PREBOOT_KEY, None);
        }
        return Cleanup::new(|| {});
    };
    save_instance_brand_colors(&color, saturation_factor, theme, &variables);
    let style = root.style();
    for (name, value) in INSTANCE_BRAND_VARIABLES.iter().zip(&variables) {
        let _ = style.set_property(name, value);
    }
    Cleanup::new(move || {
        for name in INSTANCE_BRAND_VARIABLES {
            let _ = style.remove_property(name);
        }
    })
}

/// Puts the theme and the settings of the look on `<html>`:
/// `use_theme_css_variables(ThemeCssVariables::of_settings(false, compact, instance_color))` in the window's outermost component.
pub fn use_theme_css_variables(options: ThemeCssVariables) {
    let (theme, saturation_factor) = (options.effective_theme, options.saturation_factor);
    let color = options.instance_theme_color.clone();
    let brand = (color.clone(), theme, saturation_factor);
    let look = ThemeCssVariables { instance_theme_color: None, ..options };
    use_insertion_effect(look.clone(), move || apply(&look));
    use_insertion_effect(brand.clone(), move || apply_brand(color, theme, saturation_factor));
    use_layout_effect(brand, sync_theme_color_meta);
    use_layout_effect((), || {
        || {
            let Some(root) = root() else { return };
            remove_theme_classes(&root, "");
            let names = [
                "--saturation-factor",
                "--link-decoration",
                "--markup-strikethrough-color",
                "--user-select",
                "dynamic-range-limit",
            ];
            for name in names {
                let _ = root.style().remove_property(name);
            }
            if let Some(style) = dom::document().get_element_by_id(MESSAGE_LAYOUT_STYLE_ID) {
                style.remove();
            }
        }
    });
}
