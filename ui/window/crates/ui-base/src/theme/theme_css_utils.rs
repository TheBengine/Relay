// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/utils/ThemeCssUtils.ts

//! What a theme says about itself, and its references to the user's own files. Files on the computer
//! (`fluxer-local-file(...)`) can only be read by the desktop programs, so here they are always missing.

use super::theme_css_url_gate::REJECTED_CSS_URL;
use super::theme_library::ThemeLibraryAsset;
use crate::utils::js;
use view::js_sys::{decode_uri_component, JsString, RegExp};
use view::prelude::*;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct ThemeMetadata {
    pub name: Str,
    pub description: Str,
    pub author: Str,
    pub version: Str,
    pub tags: Vec<Str>,
}

#[derive(Default)]
pub struct ThemeCssResolution {
    pub css: String,
    /// To be given back with `URL.revokeObjectURL`.
    pub object_urls: Vec<String>,
    pub missing: Vec<Str>,
}

const HEADER_COMMENT: &str = r"^\s*\/\*([\s\S]*?)\*\/";
const METADATA_LINE: &str =
    r"^\s*(?:\*\s*)?(?:@?([a-zA-Z][a-zA-Z0-9_-]*)|([a-zA-Z][a-zA-Z0-9 _-]*))\s*[:=]\s*(.*?)\s*$";
const AT_RULE_METADATA: &str = r"^\s*(?:\*\s*)?@([a-zA-Z][a-zA-Z0-9_-]*)\s+(.*?)\s*$";
const ASSET_FUNCTION: &str = r#"fluxer-theme-asset\(\s*(['"])((?:\\.|(?!\1)[^\\\n\r\u2028\u2029])*\\?)\1\s*\)"#;
const ASSET_URL: &str = r#"url\(\s*(['"]?)fluxer-theme-asset:\/\/([^'"()\s]+)\1\s*\)"#;
const LOCAL_FILE_FUNCTION: &str = r#"fluxer-local-file\(\s*(['"])((?:\\.|(?!\1)[^\\\n\r\u2028\u2029])*\\?)\1\s*\)"#;
const LOCAL_FILE_URL: &str = r#"url\(\s*(['"]?)fluxer-local-file:\/\/(?=([^'"()]+))\2\1\s*\)"#;

/// What the comment at the top of the CSS says: `@name`, `Author: ...`.
pub fn parse_theme_metadata(css: &str, fallback_name: &str) -> ThemeMetadata {
    let mut metadata = ThemeMetadata { name: fallback_name.to_string().into(), ..Default::default() };
    let header = js::matches(css, HEADER_COMMENT);
    let Some(header) = header.first() else { return metadata };
    for line in header.group(1).split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line)) {
        let line = js::trim(line);
        let line = js::trim(line.strip_prefix('*').unwrap_or(line));
        let (with_colon, at_rule) = (js::matches(line, METADATA_LINE), js::matches(line, AT_RULE_METADATA));
        let (key, value) = match (with_colon.first(), at_rule.first()) {
            (Some(found), _) => (found.group(if found.has(1) { 1 } else { 2 }), found.group(3)),
            (None, Some(found)) => (found.group(1), found.group(2)),
            _ => continue,
        };
        let key: String = key.to_lowercase().chars().filter(|c| !matches!(c, ' ' | '_' | '-')).collect();
        let text = || Str::from(js::trim(value).to_string());
        match key.as_str() {
            "name" | "title" => metadata.name = text(),
            "description" | "desc" | "summary" => metadata.description = text(),
            "author" | "authors" => metadata.author = text(),
            "version" | "ver" => metadata.version = text(),
            "tags" | "tag" => {
                let tags = value.split(',').map(js::trim).filter(|tag| !tag.is_empty());
                metadata.tags = tags.map(|tag| tag.to_string().into()).collect();
            }
            _ => {}
        }
    }
    metadata
}

fn theme_css_header(metadata: &ThemeMetadata) -> String {
    let name = if metadata.name.is_empty() { "Untitled theme" } else { &metadata.name };
    let mut lines = format!("/**\n * @name {name}\n");
    let others =
        [("description", &metadata.description), ("author", &metadata.author), ("version", &metadata.version)];
    for (key, value) in others {
        if !js::trim(value).is_empty() {
            lines += &format!(" * @{key} {}\n", js::trim(value));
        }
    }
    if !metadata.tags.is_empty() {
        let tags: Vec<&str> = metadata.tags.iter().map(|tag| &**tag).collect();
        lines += &format!(" * @tags {}\n", tags.join(", "));
    }
    lines + " */"
}

pub fn upsert_theme_css_header(css: &str, metadata: &ThemeMetadata) -> String {
    let header = theme_css_header(metadata);
    if js::matches(css, HEADER_COMMENT).is_empty() {
        return format!("{header}\n\n{css}");
    }
    // By the browser, as `$&` in a name has the meaning there that it has in the source.
    JsString::from(css).replace_by_pattern(&RegExp::new(HEADER_COMMENT, ""), &header).into()
}

pub fn create_theme_asset_reference(name_or_id: &str) -> String {
    format!("fluxer-theme-asset(\"{}\")", name_or_id.replace('"', "\\\""))
}

fn css_url(value: &str) -> String {
    format!("url(\"{}\")", value.replace('"', "\\\""))
}

fn decode_reference(value: &str) -> String {
    let plain = js::replace(value, r#"\\(["'\\])"#, |found| found.group(1).into());
    decode_uri_component(&plain).map_or(plain, String::from)
}

/// By id, name, or name in small letters; the last of several counts.
fn find_asset<'a>(assets: &'a [ThemeLibraryAsset], reference: &str) -> Option<&'a ThemeLibraryAsset> {
    let find = |wanted: &str| {
        assets.iter().rev().find(|asset| {
            *asset.id == *wanted || *asset.name == *wanted || asset.name.to_lowercase() == wanted
        })
    };
    find(reference).or_else(|| find(&reference.to_lowercase()))
}

#[derive(Clone, PartialEq, Debug)]
pub struct ThemeCssReferenceProblem {
    /// Of the theme's files, or a file on the computer.
    pub is_asset: bool,
    pub reference: String,
    /// In UTF-16 units, as the editor counts.
    pub from: u32,
    pub to: u32,
}

/// For the editor, which marks them.
pub fn find_missing_theme_css_references(css: &str, assets: &[ThemeLibraryAsset]) -> Vec<ThemeCssReferenceProblem> {
    let patterns = [(ASSET_FUNCTION, true), (ASSET_URL, true), (LOCAL_FILE_FUNCTION, false), (LOCAL_FILE_URL, false)];
    let mut problems = Vec::new();
    for (pattern, is_asset) in patterns {
        for found in js::matches(css, pattern) {
            let reference = decode_reference(found.group(2));
            if !is_asset || find_asset(assets, &reference).is_none_or(|asset| asset.data.is_none()) {
                problems.push(ThemeCssReferenceProblem { is_asset, reference, from: found.from, to: found.to });
            }
        }
    }
    problems
}

/// Puts addresses this window can load in place of the references.
pub fn resolve_theme_css_references(css: &str, assets: &[ThemeLibraryAsset]) -> ThemeCssResolution {
    let mut out = ThemeCssResolution::default();
    let mut known: Vec<(Str, String)> = Vec::new();
    let mut css = css.to_string();
    let miss = |missing: &mut Vec<Str>, reference: String| {
        if !missing.iter().any(|known| **known == *reference) {
            missing.push(reference.into());
        }
        css_url(REJECTED_CSS_URL)
    };
    for pattern in [ASSET_FUNCTION, ASSET_URL] {
        css = js::replace(&css, pattern, |found| {
            let reference = decode_reference(found.group(2));
            let asset = find_asset(assets, &reference);
            if let Some((_, url)) = asset.and_then(|asset| known.iter().find(|(id, _)| *id == asset.id)) {
                return css_url(url);
            }
            let made = asset.and_then(|asset| {
                let url = web::Url::create_object_url_with_blob(asset.data.as_ref()?).ok()?;
                Some((asset.id.clone(), url))
            });
            let Some((id, url)) = made else { return miss(&mut out.missing, reference) };
            out.object_urls.push(url.clone());
            known.push((id, url.clone()));
            css_url(&url)
        });
    }
    let mut missing_files = Vec::new();
    for pattern in [LOCAL_FILE_FUNCTION, LOCAL_FILE_URL] {
        css = js::replace(&css, pattern, |found| miss(&mut missing_files, decode_reference(found.group(2))));
    }
    out.missing.extend(missing_files);
    out.css = css;
    out
}
