// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/{EmbeddableCodeLinkContent,CodeLinkUtils}.ts, invite/utils/InviteUtils.ts and theme/utils/ThemeUtils.ts

//! Links to invites and themes in a text. Links to gifts are left out: Relay has none.

use crate::app::network_origin::Address;
use crate::runtime_config;
use base::Str;
use markdown_ast::{analyze, flags_for, LinkRef, MarkdownContext};
use std::rc::Rc;

pub const MAX_CODES_PER_MESSAGE: usize = 10;

const OFFICIAL_INVITE_LINKS: [&str; 8] = [
    "https://fluxer.app/invite",
    "https://canary.fluxer.app/invite",
    "https://web.fluxer.app/invite",
    "https://web.canary.fluxer.app/invite",
    "https://fluxer.com/invite",
    "https://canary.fluxer.com/invite",
    "https://fluxer.gg",
    "https://fluxer.gg/invite",
];
const OFFICIAL_THEME_LINKS: [&str; 6] = [
    "https://fluxer.app/theme",
    "https://canary.fluxer.app/theme",
    "https://web.fluxer.app/theme",
    "https://web.canary.fluxer.app/theme",
    "https://fluxer.com/theme",
    "https://canary.fluxer.com/theme",
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CodeLinks {
    pub invites: Rc<[Str]>,
    pub themes: Rc<[Str]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CodeLinkMatch {
    pub code: Str,
    pub matched_text: Str,
}

/// The codes of the invites and themes that a message links to.
pub fn find_code_links(content: &str) -> CodeLinks {
    // Every such link has one, also without `https://`.
    if !content.contains('/') {
        return CodeLinks::default();
    }
    let links = extract_embeddable_code_link_content(content);
    if links.is_empty() {
        return CodeLinks::default();
    }
    CodeLinks { invites: find_invites(&links).into(), themes: find_themes(&links).into() }
}

pub fn extract_embeddable_code_link_content(content: &str) -> Vec<LinkRef> {
    if content.is_empty() {
        return Vec::new();
    }
    let mut links = analyze(content, flags_for(MarkdownContext::StandardWithJumbo)).links;
    links.retain(|link| !link.escaped);
    links
}

fn normalize_url_base(url_base: &str) -> Option<String> {
    let trimmed = url_base.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    if let Some(url) = Address::parse(trimmed) {
        return Some(format!("{}{}", url.host(), url.pathname.trim_end_matches('/')));
    }
    let scheme = strip_scheme(trimmed);
    Some(scheme.unwrap_or(trimmed).to_string())
}

/// Without `http://` or `https://`, however it is written.
fn strip_scheme(text: &str) -> Option<&str> {
    strip_prefix(text, "https://").or_else(|| strip_prefix(text, "http://"))
}

fn strip_prefix<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let start = text.get(..prefix.len())?;
    start.eq_ignore_ascii_case(prefix).then(|| &text[prefix.len()..])
}

#[cfg(target_arch = "wasm32")]
fn document_host() -> String {
    view::dom::window().location().host().unwrap_or_default()
}
#[cfg(not(target_arch = "wasm32"))]
fn document_host() -> String {
    String::new()
}

fn code_link_bases(path: &str, url_bases: impl IntoIterator<Item = Str>) -> Vec<String> {
    let mut bases: Vec<String> = Vec::new();
    let host = document_host();
    let own = (!host.is_empty()).then(|| format!("{host}/{path}"));
    for base in url_bases.into_iter().filter_map(|base| normalize_url_base(&base)).chain(own) {
        if !bases.contains(&base) {
            bases.push(base);
        }
    }
    bases.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    bases
}

pub fn invite_link_bases() -> Vec<String> {
    let config = runtime_config();
    let own = std::iter::once(config.invite_url_base());
    if config.is_self_hosted() {
        let moved = config.moved_web_app_hosts().into_iter().map(|host| format!("{host}/invite").into());
        code_link_bases("invite", own.chain(moved))
    } else {
        code_link_bases("invite", own.chain(OFFICIAL_INVITE_LINKS.map(Str::Static)))
    }
}

pub fn theme_link_bases() -> Vec<String> {
    let config = runtime_config();
    let own = [config.web_app_base_url(), config.marketing_endpoint()].into_iter().filter_map(|endpoint| {
        let trimmed = endpoint.strip_suffix('/').unwrap_or(&endpoint);
        (!trimmed.is_empty()).then(|| format!("{trimmed}/theme").into())
    });
    code_link_bases("theme", own.chain(OFFICIAL_THEME_LINKS.map(Str::Static)))
}

/// `/([a-zA-Z0-9\-]{2,32})(?![a-zA-Z0-9\-])` after the slash.
fn code_after_slash(rest: &str) -> Option<&str> {
    let rest = rest.strip_prefix('/')?;
    let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '-').unwrap_or(rest.len());
    (2..=32).contains(&end).then(|| &rest[..end])
}

/// `createPattern` of the source, at the start of `text`: scheme or none, one of the bases (perhaps `/#` in it), the code.
fn code_at_start<'a>(text: &'a str, bases: &[String]) -> Option<&'a str> {
    let after = |text: &'a str| {
        bases.iter().find_map(|base| {
            let (host, path) = base.split_at(base.find('/').unwrap_or(base.len()));
            let rest = strip_prefix(text, host)?;
            let with_hash = rest.strip_prefix("/#").and_then(|rest| strip_prefix(rest, path)).and_then(code_after_slash);
            with_hash.or_else(|| strip_prefix(rest, path).and_then(code_after_slash))
        })
    };
    strip_scheme(text).and_then(after).or_else(|| after(text))
}

fn find_codes(links: &[LinkRef], bases: &[String]) -> Vec<Str> {
    let mut codes: Vec<Str> = Vec::new();
    for link in links {
        if let Some(code) = code_at_start(&link.url, bases) {
            if !codes.iter().any(|known| known == code) {
                codes.push(code.to_string().into());
            }
        }
        if codes.len() >= MAX_CODES_PER_MESSAGE {
            break;
        }
    }
    codes
}

fn find_code(text: &str, bases: &[String]) -> Option<Str> {
    let code = text.char_indices().find_map(|(at, _)| code_at_start(&text[at..], bases))?;
    Some(code.to_string().into())
}

fn find_spoilered_code_matches(links: &[LinkRef], bases: &[String]) -> Vec<CodeLinkMatch> {
    let hidden = links.iter().filter(|link| link.in_spoiler);
    let found = hidden.filter_map(|link| {
        let code = code_at_start(&link.url, bases)?.to_string().into();
        Some(CodeLinkMatch { code, matched_text: link.url.clone().into() })
    });
    found.collect()
}

pub fn find_invites(links: &[LinkRef]) -> Vec<Str> {
    find_codes(links, &invite_link_bases())
}
/// Anywhere in a text.
pub fn find_invite(content: &str) -> Option<Str> {
    find_code(content, &invite_link_bases())
}
pub fn find_invite_url(url: &str) -> Option<Str> {
    code_at_start(url, &invite_link_bases()).map(|code| code.to_string().into())
}
pub fn find_spoilered_invites(links: &[LinkRef]) -> Vec<CodeLinkMatch> {
    find_spoilered_code_matches(links, &invite_link_bases())
}

pub fn find_themes(links: &[LinkRef]) -> Vec<Str> {
    find_codes(links, &theme_link_bases())
}
pub fn find_theme_url(url: &str) -> Option<Str> {
    code_at_start(url, &theme_link_bases()).map(|code| code.to_string().into())
}
pub fn find_spoilered_themes(links: &[LinkRef]) -> Vec<CodeLinkMatch> {
    find_spoilered_code_matches(links, &theme_link_bases())
}

/// `setBareLinkBaseSource` of `AppBootstrap.tsx`: these addresses are links also without `https://`.
pub fn start() {
    markdown_ast::set_bare_link_bases(|| rx::untracked(|| [invite_link_bases(), theme_link_bases()].concat()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_in_links() {
        let bases = code_link_bases("invite", ["https://relay.example:8443/invite/".into(), "relay.gg".into()]);
        assert_eq!(bases, ["relay.example:8443/invite", "relay.gg"]);
        let too_long = format!("relay.gg/{}", "a".repeat(33));
        let at = |text| code_at_start(text, &bases);
        assert_eq!(at("https://relay.example:8443/invite/aB-9?x=1"), Some("aB-9"));
        assert_eq!(at("HTTP://RELAY.example:8443/#/invite/abc"), Some("abc"));
        assert_eq!(at("relay.gg/abc/def"), Some("abc"));
        assert_eq!(at("relay.gg/a"), None);
        assert_eq!(at(&too_long), None);
        assert_eq!(at("https://other.gg/https://relay.gg/abc"), None);
        assert_eq!(find_code("se https://relay.gg/abc ☀", &bases).as_deref(), Some("abc"));
        assert_eq!(find_code("æ relay.gg", &bases), None);
    }

    #[test]
    fn codes_of_a_message() {
        let link = |code: &str| format!("https://fluxer.app/theme/{code}");
        let text = format!("{} {} ||{}|| `{}` fluxer.com/theme/four", link("one"), link("one"), link("two"), link("three"));
        start();
        assert_eq!(find_code_links(&text).themes.to_vec(), ["one", "two", "four"]);
        let links = extract_embeddable_code_link_content(&text);
        assert_eq!(find_spoilered_themes(&links).len(), 1);
        assert_eq!(find_code_links("nothing here"), CodeLinks::default());
    }
}
