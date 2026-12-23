// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/TrackingUrlSanitizer.ts

//! Takes from an address what only follows people. The rules, with regular expressions of the browser, are in
//! `tracking_url_rules.json` (`scripts/tracking_rules.mjs`).

use js_sys::{decode_uri, decode_uri_component, RegExp};
use serde::Deserialize;
use web_sys::{Url, UrlSearchParams};

const MAX_REWRITE_DEPTH: u32 = 2;
const YOUTUBE_HOSTS: [&str; 3] = ["youtube.com", "youtu.be", "youtube-nocookie.com"];
const YOUTUBE_TRACKING_PARAMS: [&str; 3] = ["si", "is", "pp"];

#[derive(Deserialize)]
struct Pattern {
    source: String,
    flags: String,
}
impl Pattern {
    fn regex(&self) -> RegExp {
        RegExp::new(&self.source, &self.flags)
    }
    fn matches(&self, value: &str) -> bool {
        self.regex().test(value)
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Replaced {
    Text(String),
    Pattern(Pattern),
}
#[derive(Deserialize)]
struct Replace {
    text: Replaced,
    #[serde(default)]
    with: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Amp {
    regex: Option<Pattern>,
    replace: Option<Replace>,
    slice_trailing: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
struct Decode {
    param: Option<String>,
    json_key: Option<String>,
    encoding: Option<String>,
    target_path: bool,
    handler: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rule {
    r#match: Pattern,
    #[serde(default, rename = "matchURL")]
    match_url: bool,
    hosts: Option<Vec<String>>,
    #[serde(default)]
    remove_params: Vec<String>,
    #[serde(default)]
    remove_from_path: Vec<Pattern>,
    #[serde(default)]
    exclude: Vec<Pattern>,
    redirect_param: Option<String>,
    #[serde(rename = "AMP")]
    amp: Option<Amp>,
    decode: Option<Decode>,
    #[serde(default)]
    allow_params: Vec<String>,
    #[serde(default)]
    remove_empty_param_values: bool,
}

thread_local! {
    static RULES: Vec<Rule> =
        serde_json::from_str(include_str!("tracking_url_rules.json")).expect("the rules are written by a script");
}

fn parse_http_url(value: &str) -> Option<Url> {
    Url::new(value).ok().filter(|url| matches!(url.protocol().as_str(), "http:" | "https:"))
}
fn is_http_url(value: &str) -> bool {
    parse_http_url(value).is_some()
}
fn is_host_of(host: &str, hostname: &str) -> bool {
    hostname.strip_suffix(host).is_some_and(|before| before.is_empty() || before.ends_with('.'))
}

fn find_rules<'a>(rules: &'a [Rule], url: &Url) -> Vec<&'a Rule> {
    let hostname = url.hostname().to_lowercase();
    let applies = |rule: &&Rule| match &rule.hosts {
        _ if rule.match_url => rule.r#match.matches(&url.href()),
        Some(hosts) => hosts.iter().any(|host| is_host_of(host, &hostname)),
        None => rule.r#match.matches(&hostname),
    };
    rules.iter().filter(applies).collect()
}

fn find_param_case_insensitive(params: &UrlSearchParams, target: &str) -> Option<String> {
    let entries = js_sys::try_iter(params).ok().flatten()?;
    entries.flatten().map(|entry| js_sys::Array::from(&entry)).find_map(|entry| {
        let key = entry.get(0).as_string()?;
        (key.to_lowercase() == target.to_lowercase()).then(|| entry.get(1).as_string()).flatten()
    })
}

fn remove_tracking_params(url: &Url, rules: &[&Rule]) {
    let params = url.search_params();
    let is_youtube = YOUTUBE_HOSTS.iter().any(|host| is_host_of(host, &url.hostname()));
    let youtube = YOUTUBE_TRACKING_PARAMS.into_iter().filter(|_| is_youtube);
    for param in rules.iter().flat_map(|rule| &rule.remove_params).map(String::as_str).chain(youtube) {
        let is_allowed = rules.iter().any(|rule| rule.allow_params.iter().any(|allowed| allowed == param));
        if !is_allowed && params.has(param) {
            params.delete(param);
        }
    }
}

fn replace(value: &str, pattern: &Pattern, with: &str) -> String {
    js_sys::JsString::from(value).replace_by_pattern(&pattern.regex(), with).into()
}

fn remove_tracking_path_parts(url: &Url, rules: &[&Rule]) {
    let before = url.pathname();
    let after = rules.iter().flat_map(|rule| &rule.remove_from_path).fold(before.clone(), |path, pattern| replace(&path, pattern, ""));
    if after != before {
        url.set_pathname(&after);
    }
}

fn decode_component(value: &str) -> Option<String> {
    decode_uri_component(value).ok().map(Into::into)
}
fn decode_base64(value: &str) -> String {
    let decoded = web_sys::window().and_then(|window| window.atob(value).ok());
    decoded.unwrap_or_else(|| value.to_string())
}
fn decode_hex(value: &str) -> String {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() % 2 != 0 || !bytes.iter().all(u8::is_ascii_hexdigit) {
        return value.to_string();
    }
    let digit = |byte: u8| char::from(byte).to_digit(16).unwrap_or_default() as u8;
    bytes.chunks(2).map(|pair| char::from(digit(pair[0]) * 16 + digit(pair[1]))).collect()
}
fn decode_value(value: &str, encoding: Option<&str>) -> String {
    match encoding.unwrap_or("base64") {
        "base64" => decode_base64(value),
        "url" => decode_uri(value).map_or_else(|_| value.to_string(), Into::into),
        "urlComponent" => decode_component(value).unwrap_or_else(|| value.to_string()),
        "hex" => decode_hex(value),
        _ => value.to_string(),
    }
}

fn json_text(json: &str, key: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    value.get(key)?.as_str().map(str::to_string)
}

/// The original address, what was decoded from it, and the last part of its path.
fn handler_target(handler: &str, url: &Url, decoded: &str, last_path: &str) -> Option<String> {
    let original = url.href();
    match handler {
        "patchbot.io" => decode_component(decoded.replace("%3D", "=").split('|').nth(2).filter(|target| !target.is_empty())?),
        "urldefense.proofpoint.com" => {
            let target = url.search_params().get("u").filter(|target| !target.is_empty())?;
            Some(decode_component(&target.replace('-', "%"))?.replace('_', "/").replace("%2F", "/"))
        }
        "stardockentertainment.info" => Some(decode_base64(last_path).replacen("watch>v=", "watch?v=", 1)),
        "steam.gs" => original.split("%3Eutm_").next().map(str::to_string),
        "0yxjo.mjt.lu" | "deals.dominos.co.nz" => Some(decode_base64(last_path)),
        "click.redditmail.com" => {
            let found = RegExp::new(r"https:\/\/click\.redditmail\.com\/CL0\/(.*?)\/", "i").exec(&original)?;
            decode_component(&found.get(1).as_string().filter(|target| !target.is_empty())?)
        }
        "redirectingat.com" => {
            let mut parts = original.split("?id");
            let host = parts.next()?;
            match parts.next().filter(|target| host == "https://go.redirectingat.com/" && !target.is_empty()) {
                None => Some(original.clone()),
                Some(target) => Url::new(&format!("{host}?id={}", decode_component(target)?)).ok()?.search_params().get("url"),
            }
        }
        "twitch.tv-email" => {
            let channel = json_text(decoded, "channel").filter(|_| json_text(decoded, "name").as_deref() == Some("twitch_favorite_up"))?;
            Some(format!("https://www.twitch.tv/{channel}"))
        }
        _ => None,
    }
}

fn resolve_redirect(url: &Url, rules: &[&Rule]) -> Option<String> {
    rules.iter().filter_map(|rule| rule.redirect_param.as_deref().filter(|param| !param.is_empty())).find_map(|param| {
        let target = find_param_case_insensitive(&url.search_params(), param).filter(|target| !target.is_empty())?;
        if is_http_url(&target) { Some(target) } else { decode_component(&target).filter(|decoded| is_http_url(decoded)) }
    })
}

fn resolve_decoded_url(url: &Url, rules: &[&Rule]) -> Option<String> {
    let path = url.pathname();
    let last_path = path.rsplit('/').next().unwrap_or_default();
    rules.iter().filter_map(|rule| rule.decode.as_ref()).find_map(|decode| {
        let encoded = if decode.target_path { Some(last_path.to_string()) } else { url.search_params().get(decode.param.as_deref()?) }?;
        let decoded = decode_value(&encoded, decode.encoding.as_deref());
        let target = match (&decode.handler, &decode.json_key) {
            (Some(handler), _) => handler_target(handler, url, &decoded, last_path),
            (None, Some(key)) => json_text(&decoded, key),
            (None, None) => Some(decoded),
        };
        target.filter(|target| is_http_url(target))
    })
}

fn resolve_amp_target(pattern: &Pattern, value: &str) -> Option<String> {
    let found = pattern.regex().exec(value)?;
    let decoded = decode_component(&found.get(1).as_string().filter(|target| !target.is_empty())?).filter(|decoded| !decoded.is_empty())?;
    let lower = decoded.to_ascii_lowercase();
    let is_absolute = lower.starts_with("http://") || lower.starts_with("https://");
    Some(if is_absolute { decoded } else { format!("https://{decoded}") }).filter(|candidate| is_http_url(candidate))
}

/// The address, and whether it is another one that stood inside it.
fn remove_amp_wrappers(value: String, rules: &[&Rule]) -> (String, bool) {
    let (mut result, mut is_target) = (value, false);
    for amp in rules.iter().filter_map(|rule| rule.amp.as_ref()) {
        if let Some(Replace { text, with }) = &amp.replace {
            result = match text {
                Replaced::Text(text) => result.replacen(text.as_str(), with, 1),
                Replaced::Pattern(pattern) => replace(&result, pattern, with),
            };
        }
        if let Some(target) = amp.regex.as_ref().and_then(|pattern| resolve_amp_target(pattern, &result)) {
            result = target;
            is_target = true;
        }
        let trailing = amp.slice_trailing.as_deref().filter(|trailing| !trailing.is_empty());
        for end in trailing.into_iter().chain(["%3Famp", "amp/"]) {
            if let Some(before) = result.strip_suffix(end) {
                result.truncate(before.len());
            }
        }
    }
    (result, is_target)
}

fn preserve_source_hash(target: String, source: &Url) -> String {
    let hash = source.hash();
    let has_empty_hash = hash.is_empty() && source.href().ends_with('#');
    if hash.is_empty() && !has_empty_hash {
        return target;
    }
    let Some(parsed) = parse_http_url(&target) else { return target };
    if !hash.is_empty() {
        parsed.set_hash(&hash);
    }
    let result = parsed.href();
    if has_empty_hash && parsed.hash().is_empty() && !result.ends_with('#') { format!("{result}#") } else { result }
}

/// As long as JavaScript counts: a rewritten address may not grow.
fn length(value: &str) -> usize {
    value.encode_utf16().count()
}

fn sanitize_at_depth(all: &[Rule], value: &str, depth: u32) -> String {
    let unchanged = || value.to_string();
    let Some(source) = parse_http_url(value) else { return unchanged() };
    let rules = find_rules(all, &source);
    let before = source.href();
    if rules.iter().any(|rule| rule.exclude.iter().any(|pattern| pattern.matches(&before))) {
        return unchanged();
    }
    let may_follow = depth < MAX_REWRITE_DEPTH;
    if let Some(redirect) = resolve_redirect(&source, &rules).filter(|_| may_follow) {
        let sanitized = sanitize_at_depth(all, &preserve_source_hash(redirect, &source), depth + 1);
        return if length(&sanitized) <= length(value) { sanitized } else { unchanged() };
    }
    let (search, path) = (source.search_params().to_string(), source.pathname());
    remove_tracking_params(&source, &rules);
    remove_tracking_path_parts(&source, &rules);
    let mut changed = search != source.search_params().to_string() || path != source.pathname();
    let cleaned = source.href();
    let (mut result, is_target) = remove_amp_wrappers(cleaned.clone(), &rules);
    changed |= result != cleaned;
    if is_target && may_follow {
        let sanitized = sanitize_at_depth(all, &preserve_source_hash(result.clone(), &source), depth + 1);
        changed |= sanitized != result;
        result = sanitized;
    }
    let Some(unwrapped) = parse_http_url(&result) else { return unchanged() };
    if let Some(decoded) = resolve_decoded_url(&unwrapped, &rules).filter(|_| may_follow) {
        result = sanitize_at_depth(all, &preserve_source_hash(decoded, &source), depth + 1);
        changed = true;
    }
    if rules.iter().any(|rule| rule.remove_empty_param_values) {
        let shorter = result.replace("=&", "&");
        let shorter = shorter.strip_suffix('=').unwrap_or(&shorter).to_string();
        changed |= shorter != result;
        result = shorter;
    }
    if !changed || length(&result) > length(value) { unchanged() } else { result }
}

pub fn sanitize_tracking_url(value: &str) -> String {
    RULES.with(|rules| sanitize_at_depth(rules, value, 0))
}

/// Reads the rules as a check that the script and the shapes above belong together.
#[cfg(test)]
mod tests {
    #[test]
    fn rules_are_read() {
        super::RULES.with(|rules| assert!(rules.len() > 200));
    }
}
