// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/utils/ThemeCssUrlGate.ts

//! What may stand in CSS that a user or an instance wrote: every address it could load
//! something from is checked, and replaced by an empty one when it is not allowed.

use super::attachment_cdn_url::{is_attachment_cdn_url, parse_endpoint, parse_url};
use super::css_tokenizer::{tokenize, Token, TokenType};
use crate::utils::js;
use std::cell::RefCell;
use view::web::{Url, UrlSearchParams};
use view::Str;

pub const REJECTED_CSS_URL: &str = "data:,";
const REJECTED_CSS_VALUE: &str = "url(\"data:,\")";
const MAX_KEPT_MEDIA_URLS: usize = 32;

const OWNED_ASSETS: [&str; 6] = ["avatars", "icons", "banners", "splashes", "embed-splashes", "role-icons"];
const BRANDING_ASSETS: [&str; 3] = ["branding", "branding-backdrops", "custom-badges"];
const FONT_STYLESHEET_ORIGINS: [&str; 2] = ["https://fonts.googleapis.com", "https://api.fonts.coollabs.io"];
const FONT_FILES: [(&str, &str); 2] = [("https://fonts.gstatic.com", "/s/"), ("https://cdn.fonts.coollabs.io", "/")];
const URL_FUNCTIONS: [&str; 9] = [
    "url",
    "url-prefix",
    "domain",
    "src",
    "image",
    "image-set",
    "-webkit-image-set",
    "cross-fade",
    "-webkit-cross-fade",
];
const FUNCTIONS_ALLOWED_IN_URL_FUNCTIONS: [&str; 4] = ["url", "image-set", "-webkit-image-set", "type"];

/// Where addresses may lead.
#[derive(Clone, PartialEq, Default)]
pub struct ThemeCssGatePolicy {
    pub media_endpoint: Str,
    /// The `blob:` addresses that this window made for the user's own files.
    pub object_urls: Vec<String>,
    pub instance_origins: Vec<String>,
    pub trusted_sites: Vec<Str>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct ThemeCssGateResult {
    pub css: String,
    /// The CSS does not stay the same when it is checked again, so none of it is used.
    pub rejected: bool,
    pub blocked: Vec<String>,
    /// Sites the user could trust to let what was blocked through.
    pub blocked_sites: Vec<String>,
    pub kept_media_urls: Vec<String>,
}

/// An address and the signed one to put in its place.
pub type SignedUrls = Vec<(String, String)>;

struct Replacement {
    from: usize,
    to: usize,
    text: String,
}

#[derive(Default)]
struct GatePass {
    css: String,
    changed: bool,
    blocked: Vec<String>,
    blocked_sites: Vec<String>,
    kept_media_urls: Vec<String>,
}

fn has_encoded_separator(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    value.contains("%2f") || value.contains("%5c") || value.contains('\\')
}
fn all_of(text: &str, allowed: impl Fn(u8) -> bool) -> bool {
    !text.is_empty() && text.bytes().all(allowed)
}
fn alphanumeric(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
}
fn is_snowflake(text: &str) -> bool {
    all_of(text, |byte| byte.is_ascii_digit()) && !text.starts_with('0')
}
/// A name of `allowed` characters, a dot, and an ending.
fn is_filename(text: &str, name_ok: impl Fn(&str) -> bool) -> bool {
    text.split_once('.').is_some_and(|(name, ending)| name_ok(name) && all_of(ending, alphanumeric))
}
fn is_asset_filename(text: &str) -> bool {
    is_filename(text, |name| all_of(name, |byte| alphanumeric(byte) || byte == b'_'))
}
fn has_no_login(url: &Url) -> bool {
    url.username().is_empty() && url.password().is_empty()
}

/// The address with only those of its parameters that `known` lists and `ok` lets through.
fn with_parameters(url: &Url, known: &[&str], ok: impl Fn(&str) -> bool) -> Option<String> {
    let query = UrlSearchParams::new().ok()?;
    let given = url.search_params();
    for name in known {
        if let Some(value) = given.get(name).filter(|value| ok(value)) {
            query.set(name, &value);
        }
    }
    let query = String::from(query.to_string());
    let (start, query) = if query.is_empty() { ("", query) } else { ("?", query) };
    Some(format!("{}{}{start}{query}", url.origin(), url.pathname()))
}

fn canonical_attachment_url(value: &str, media_endpoint: &str) -> Option<String> {
    if has_encoded_separator(value) || !is_attachment_cdn_url(value, media_endpoint) {
        return None;
    }
    let url = parse_url(value).filter(|url| url.hash().is_empty())?;
    with_parameters(&url, &["ex", "is", "hm"], |value| all_of(value, |byte| byte.is_ascii_hexdigit()))
}

fn is_media_asset_path(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    match parts.as_slice() {
        ["emojis" | "stickers", file] => is_filename(file, is_snowflake),
        ["guilds", guild, "users", user, "avatars" | "banners", file] => {
            is_snowflake(guild) && is_snowflake(user) && is_asset_filename(file)
        }
        ["emojis" | "stickers" | "guilds", ..] => false,
        [prefix, owner, file] if is_asset_filename(file) => {
            if OWNED_ASSETS.contains(prefix) {
                return is_snowflake(owner);
            }
            let named = |byte: u8| alphanumeric(byte) || byte == b'_' || byte == b'-';
            BRANDING_ASSETS.contains(prefix) && owner.len() <= 128 && all_of(owner, named)
        }
        _ => false,
    }
}

fn canonical_media_asset_url(value: &str, media_endpoint: &str) -> Option<String> {
    if has_encoded_separator(value) {
        return None;
    }
    let endpoint = parse_endpoint(media_endpoint)?;
    let url = parse_url(value).filter(|url| url.hash().is_empty() && has_no_login(url))?;
    if url.origin() != endpoint.origin {
        return None;
    }
    let path = url.pathname();
    let base = if endpoint.base_path == "/" { "" } else { &endpoint.base_path };
    if !is_media_asset_path(path.strip_prefix(base)?.strip_prefix('/')?) {
        return None;
    }
    with_parameters(&url, &["size", "quality", "animated", "format"], |value| {
        value.len() <= 16 && all_of(value, alphanumeric)
    })
}

/// The site of an address that the user may choose to trust.
pub fn trustable_site_of(value: &str) -> Option<String> {
    let url = parse_url(js::trim(value)).filter(|url| url.protocol() == "https:" && has_no_login(url))?;
    let host = url.hostname();
    let ok = host.contains('.') && host.split('.').all(|part| all_of(part, |byte| alphanumeric(byte) || byte == b'-'));
    ok.then(|| url.origin())
}

fn is_instance_url(value: &str, origins: &[String]) -> bool {
    !origins.is_empty()
        && parse_url(value).is_some_and(|url| {
            matches!(url.protocol().as_str(), "https:" | "http:") && has_no_login(&url) && origins.contains(&url.origin())
        })
}

fn is_font_file(value: &str) -> bool {
    parse_url(value).filter(has_no_login).is_some_and(|url| {
        let origin = url.origin();
        FONT_FILES.iter().any(|(known, path)| *known == origin && url.pathname().starts_with(path))
    })
}

fn is_font_stylesheet(value: &str) -> bool {
    parse_url(value).filter(has_no_login).is_some_and(|url| {
        FONT_STYLESHEET_ORIGINS.contains(&url.origin().as_str()) && matches!(url.pathname().as_str(), "/css" | "/css2")
    })
}

fn is_data_url(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    let Some((kind, _)) = value.strip_prefix("data:").and_then(|rest| rest.split_once([';', ','])) else {
        return false;
    };
    match kind.split_once('/') {
        Some(("image", kind)) => matches!(kind, "png" | "jpeg" | "gif" | "webp" | "avif" | "svg+xml"),
        Some(("font", kind)) => all_of(kind, |byte| alphanumeric(byte) || matches!(byte, b'.' | b'+' | b'-')),
        Some(("application", "font-woff" | "font-woff2" | "vnd.ms-fontobject")) => true,
        Some(("application", kind)) => kind.strip_prefix("x-font-").is_some_and(|kind| all_of(kind, alphanumeric)),
        _ => false,
    }
}

fn allowed_value(value: &str, in_font_face: bool, policy: &ThemeCssGatePolicy) -> Option<String> {
    let value = js::trim(value);
    let when = |ok: bool| ok.then(|| value.to_string());
    if value == REJECTED_CSS_URL {
        return when(true);
    }
    if let Some(fragment) = value.strip_prefix('#') {
        return when(!in_font_face && !fragment.contains(['/', '\\', ':']));
    }
    if is_data_url(value) {
        return when(true);
    }
    if value.get(..5).is_some_and(|start| start.eq_ignore_ascii_case("blob:")) {
        return when(policy.object_urls.iter().any(|url| url == value));
    }
    if is_instance_url(value, &policy.instance_origins) {
        return when(true);
    }
    if in_font_face {
        return when(is_font_file(value));
    }
    if trustable_site_of(value).is_some_and(|site| policy.trusted_sites.iter().any(|trusted| **trusted == *site)) {
        return when(true);
    }
    canonical_attachment_url(value, &policy.media_endpoint)
        .or_else(|| canonical_media_asset_url(value, &policy.media_endpoint))
}

fn quote_css_string(value: &str) -> String {
    let mut quoted = String::from("\"");
    for c in value.chars() {
        match c {
            '\\' | '"' | '\n' | '\r' | '\u{c}' => quoted += &format!("\\{:x} ", u32::from(c)),
            _ => quoted.push(c),
        }
    }
    quoted + "\""
}

fn is_value(token: &Token) -> bool {
    matches!(token.kind, TokenType::String | TokenType::Url)
}
fn closer_of(kind: TokenType) -> Option<TokenType> {
    match kind {
        TokenType::Function | TokenType::OpenParen => Some(TokenType::CloseParen),
        TokenType::OpenSquare => Some(TokenType::CloseSquare),
        TokenType::OpenCurly => Some(TokenType::CloseCurly),
        _ => None,
    }
}

fn matching_close_index(tokens: &[Token], open: usize) -> usize {
    let mut expected = Vec::new();
    for (index, token) in tokens.iter().enumerate().skip(open) {
        if let Some(closer) = closer_of(token.kind) {
            expected.push(closer);
        } else if expected.last() == Some(&token.kind) {
            expected.pop();
            if expected.is_empty() {
                return index;
            }
        }
    }
    tokens.len().saturating_sub(1)
}

fn import_rule_end_index(tokens: &[Token], rule: usize) -> usize {
    let last = tokens.len().saturating_sub(1);
    let mut index = rule;
    while index < last {
        match tokens.get(index).map(|token| token.kind) {
            Some(TokenType::Semicolon | TokenType::CloseCurly) => return index,
            Some(TokenType::OpenCurly) => return matching_close_index(tokens, index),
            Some(kind) if closer_of(kind).is_some() => index = matching_close_index(tokens, index),
            _ => {}
        }
        index += 1;
    }
    last
}

fn import_target(tokens: &[Token], rule: usize, end: usize) -> Option<&str> {
    let prelude: Vec<&Token> = tokens
        .get(rule + 1..end)?
        .iter()
        .filter(|token| !matches!(token.kind, TokenType::Whitespace | TokenType::Comment))
        .collect();
    match prelude.as_slice() {
        [value] if is_value(value) => Some(&value.value),
        [function, value, close]
            if function.kind == TokenType::Function
                && function.value.eq_ignore_ascii_case("url")
                && value.kind == TokenType::String
                && close.kind == TokenType::CloseParen =>
        {
            Some(&value.value)
        }
        _ => None,
    }
}

enum Kept {
    AsItIs,
    Changed(Replacement),
    Refused,
}

struct Pass<'a> {
    css: &'a str,
    policy: &'a ThemeCssGatePolicy,
    signed: &'a SignedUrls,
    out: GatePass,
    replacements: Vec<Replacement>,
}

impl Pass<'_> {
    fn slice(&self, from: usize, to: usize) -> &str {
        self.css.get(from..to).unwrap_or_default()
    }

    fn keep_value(&mut self, token: &Token, in_font_face: bool) -> Kept {
        let original = &token.value;
        let Some(allowed) = allowed_value(original, in_font_face, self.policy) else {
            if let Some(site) = trustable_site_of(original).filter(|_| !in_font_face) {
                if !self.out.blocked_sites.contains(&site) {
                    self.out.blocked_sites.push(site);
                }
            }
            return Kept::Refused;
        };
        let mut next = allowed.clone();
        let endpoint = &self.policy.media_endpoint;
        if !in_font_face && canonical_attachment_url(&allowed, endpoint).as_ref() == Some(&allowed) {
            let kept = &mut self.out.kept_media_urls;
            if !kept.contains(&allowed) {
                if kept.len() >= MAX_KEPT_MEDIA_URLS {
                    return Kept::Refused;
                }
                kept.push(allowed.clone());
            }
            if let Some((_, signed)) = self.signed.iter().find(|(url, _)| *url == allowed) {
                next = signed.clone();
            }
        }
        if next == *original {
            return Kept::AsItIs;
        }
        let quoted = quote_css_string(&next);
        let text = if token.kind == TokenType::Url { format!("url({quoted})") } else { quoted };
        Kept::Changed(Replacement { from: token.from, to: token.to, text })
    }

    fn reject(&mut self, from: usize, to: usize, value: String) {
        self.replacements.push(Replacement { from, to, text: REJECTED_CSS_VALUE.into() });
        self.out.blocked.push(value);
    }

    /// `url(...)`, `image-set(...)` and the like, from its name to its closing bracket.
    fn check_function(&mut self, tokens: &[Token], in_font_face: bool) {
        let (Some(first), Some(last)) = (tokens.first(), tokens.last()) else { return };
        let mut values = Vec::new();
        let mut refused = last.kind != TokenType::CloseParen;
        let mut index = 1;
        while index + 1 < tokens.len() {
            let Some(token) = tokens.get(index) else { break };
            match token.kind {
                TokenType::Function => {
                    let name = token.value.to_lowercase();
                    if !FUNCTIONS_ALLOWED_IN_URL_FUNCTIONS.contains(&name.as_str()) {
                        refused = true;
                    } else if name == "type" {
                        let close = matching_close_index(tokens, index);
                        let inside = tokens.get(index + 1..close).unwrap_or_default();
                        refused |=
                            inside.iter().any(|token| !matches!(token.kind, TokenType::String | TokenType::Whitespace));
                        index = close;
                    }
                }
                TokenType::String | TokenType::Url => values.push(token),
                TokenType::BadUrl | TokenType::BadString | TokenType::OpenCurly | TokenType::OpenSquare => {
                    refused = true
                }
                _ => {}
            }
            index += 1;
        }
        refused |= values.is_empty() && first.value.eq_ignore_ascii_case("url");
        let mut changes = Vec::new();
        let mut refused_value = None;
        if !refused {
            for value in values {
                match self.keep_value(value, in_font_face) {
                    Kept::AsItIs => {}
                    Kept::Changed(change) => changes.push(change),
                    Kept::Refused => {
                        refused_value = Some(value.value.clone());
                        refused = true;
                        break;
                    }
                }
            }
        }
        if refused {
            let value = refused_value.unwrap_or_else(|| self.slice(first.from, last.to).into());
            self.reject(first.from, last.to, value);
        } else {
            self.replacements.extend(changes);
        }
    }

    fn run(mut self) -> GatePass {
        let tokens = tokenize(self.css);
        let mut font_face_end = None;
        let mut index = 0;
        while let Some(token) = tokens.get(index) {
            let in_font_face = font_face_end.is_some_and(|end| index <= end);
            match token.kind {
                TokenType::AtKeyword => match token.value.to_lowercase().as_str() {
                    "import" => {
                        let end = import_rule_end_index(&tokens, index);
                        let to = tokens.get(end).map_or(self.css.len(), |token| token.to);
                        let target = import_target(&tokens, index, end);
                        if !target.is_some_and(is_font_stylesheet) {
                            self.replacements.push(Replacement { from: token.from, to, text: " ".into() });
                            let blocked = target.unwrap_or_else(|| self.slice(token.from, to)).to_string();
                            self.out.blocked.push(blocked);
                        }
                        index = end;
                    }
                    "font-face" => {
                        let stop = |token: &Token| {
                            matches!(token.kind, TokenType::OpenCurly | TokenType::Semicolon | TokenType::Eof)
                        };
                        let block = tokens.iter().enumerate().skip(index).find(|(_, token)| stop(token));
                        if let Some((open, Token { kind: TokenType::OpenCurly, .. })) = block {
                            font_face_end = Some(matching_close_index(&tokens, open));
                        }
                    }
                    _ => {}
                },
                TokenType::BadUrl => self.reject(token.from, token.to, self.slice(token.from, token.to).into()),
                TokenType::Url => match self.keep_value(token, in_font_face) {
                    Kept::AsItIs => {}
                    Kept::Changed(change) => self.replacements.push(change),
                    Kept::Refused => self.reject(token.from, token.to, token.value.clone()),
                },
                TokenType::Function if URL_FUNCTIONS.contains(&token.value.to_lowercase().as_str()) => {
                    let close = matching_close_index(&tokens, index);
                    self.check_function(tokens.get(index..=close).unwrap_or_default(), in_font_face);
                    index = close;
                }
                _ => {}
            }
            index += 1;
        }
        self.replacements.sort_by_key(|replacement| replacement.from);
        let mut position = 0;
        for Replacement { from, to, text } in &self.replacements {
            self.out.css += self.css.get(position..*from).unwrap_or_default();
            self.out.css += text;
            position = *to;
        }
        self.out.css += self.css.get(position..).unwrap_or_default();
        self.out.changed = !self.replacements.is_empty();
        self.out
    }
}

fn run_pass(css: &str, policy: &ThemeCssGatePolicy, signed: &SignedUrls) -> GatePass {
    Pass { css, policy, signed, out: GatePass::default(), replacements: Vec::new() }.run()
}

fn run_gate(css: &str, policy: &ThemeCssGatePolicy, signed: &SignedUrls) -> ThemeCssGateResult {
    let pass = run_pass(css, policy, signed);
    let check = run_pass(&pass.css, policy, &Vec::new());
    let rejected = check.changed || check.css != pass.css;
    let mut blocked: Vec<String> = Vec::new();
    for value in pass.blocked {
        if !js::trim(&value).is_empty() && !blocked.contains(&value) {
            blocked.push(value);
        }
    }
    ThemeCssGateResult {
        css: if rejected { String::new() } else { pass.css },
        rejected,
        blocked,
        blocked_sites: pass.blocked_sites,
        kept_media_urls: if rejected { Vec::new() } else { check.kept_media_urls },
    }
}

thread_local! {
    static LAST: RefCell<Option<(String, ThemeCssGatePolicy, ThemeCssGateResult)>> = const { RefCell::new(None) };
}

pub fn gate_theme_css(css: &str, policy: &ThemeCssGatePolicy) -> ThemeCssGateResult {
    let known = LAST.with_borrow(|last| {
        last.as_ref().filter(|(of, under, _)| of == css && under == policy).map(|(.., result)| result.clone())
    });
    known.unwrap_or_else(|| {
        let result = run_gate(css, policy, &Vec::new());
        LAST.set(Some((css.into(), policy.clone(), result.clone())));
        result
    })
}

/// Puts signed addresses into CSS that [`gate_theme_css`] has let through.
pub fn sign_gated_css(css: &str, policy: &ThemeCssGatePolicy, signed: &SignedUrls) -> ThemeCssGateResult {
    let accepted = signed.iter().filter(|(url, signed)| {
        signed != url && canonical_attachment_url(signed, &policy.media_endpoint).as_ref() == Some(signed)
    });
    run_gate(css, policy, &accepted.cloned().collect())
}
