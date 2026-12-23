// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/navigation/utils/{DeepLinkUtils,AppPageLinks}.ts,
// features/user/components/settings_utils/{UserSettingsDeepLinks,SettingsNavigationGroups}.ts and
// features/invite/utils/InviteUtils.ts

//! What an address means to the window. Only reads it; going there belongs to the frame.

use super::routes;
use crate::app::network_origin::{Address, OFFICIAL_WEB_APP_HOSTS};
use crate::runtime_config;
use base::{Id, Str};

const APP_PROTOCOL: &str = "fluxer://";
const OFFICIAL_LEGACY_APP_HOSTS: &[&str] = &["fluxer.app", "canary.fluxer.app"];
const OFFICIAL_INVITE_BASES: &[&str] = &[
    "fluxer.app/invite",
    "canary.fluxer.app/invite",
    "web.fluxer.app/invite",
    "web.canary.fluxer.app/invite",
    "fluxer.com/invite",
    "canary.fluxer.com/invite",
    "fluxer.gg",
    "fluxer.gg/invite",
];
const USER_SETTINGS_TABS: &[&str] = &[
    "my_profile",
    "account_security",
    "plutonium",
    "subscriptions",
    "operator_pass",
    "gift_inventory",
    "payments",
    "privacy_safety",
    "authorized_apps",
    "blocked_users",
    "devices",
    "appearance",
    "themes",
    "accessibility",
    "chat_settings",
    "voice_video",
    "notifications",
    "desktop_settings",
    "advanced_settings",
    "client_developer_settings",
    "embed_debugger",
    "applications",
    "component_gallery",
    "language",
    "keybinds",
    "linked_accounts",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelLink {
    /// `None`: a private channel (`@me`).
    pub guild: Option<Id>,
    pub channel: Id,
    pub message: Option<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppPage {
    Discovery,
    Plutonium,
    Favorites,
    DirectMessages,
}

/// Neither set: the settings themselves. The section is as written, nobody has checked that it exists.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserSettingsLink {
    pub tab: Option<&'static str>,
    pub section: Option<Str>,
}

pub fn is_app_protocol_url(url: &str) -> bool {
    url.get(..APP_PROTOCOL.len()).is_some_and(|start| start.eq_ignore_ascii_case(APP_PROTOCOL))
}

/// `fluxer://settings/user?tab=x` is `/settings/user?tab=x`.
fn app_route_path(url: &str) -> Option<String> {
    if !is_app_protocol_url(url) || url.contains(['"', '\'', '<', '>', '\\', '|', '\t', '\r', '\n']) {
        return None;
    }
    let path = &url[APP_PROTOCOL.len()..];
    let path = path.strip_prefix("-/").unwrap_or(path);
    Some(format!("/{}", path.trim_start_matches('/')))
}

fn page_host() -> Option<String> {
    Some(web_sys::window()?.location().host().ok()?.to_lowercase()).filter(|host| !host.is_empty())
}

/// Whether the host serves this window: the page's own, the server's, or one of Fluxer's.
pub fn is_internal_channel_host(host: &str) -> bool {
    is_internal(host, page_host().as_deref())
}

fn is_internal(host: &str, here: Option<&str>) -> bool {
    let host = host.to_lowercase();
    if host.is_empty() {
        return false;
    }
    let config = runtime_config();
    here == Some(host.as_str())
        || *config.marketing_host().to_lowercase() == *host
        || Address::parse(&config.web_app_base_url()).is_some_and(|url| url.host() == host)
        || (!config.is_self_hosted() && [OFFICIAL_WEB_APP_HOSTS, OFFICIAL_LEGACY_APP_HOSTS].concat().contains(&host.as_str()))
}

/// `parseChannelJumpLink` and `parseMessageJumpLink`
pub fn parse_channel_link(url: &str) -> Option<ChannelLink> {
    let url = Address::parse(url)?;
    if !is_internal_channel_host(&url.host()) {
        return None;
    }
    channel_link_of(&url.pathname)
}

fn channel_link_of(path: &str) -> Option<ChannelLink> {
    let id = |text: &str| Id::parse(text).filter(|id| id.is_snowflake() && id.0 > 0);
    let parts: Vec<&str> = path.strip_prefix("/channels/")?.split('/').filter(|part| !part.is_empty()).collect();
    let (scope, channel, message) = match parts[..] {
        [scope, channel] => (scope, channel, None),
        [scope, channel, message] => (scope, channel, Some(id(message)?)),
        _ => return None,
    };
    let guild = if scope == "@me" { None } else { Some(id(scope)?) };
    Some(ChannelLink { guild, channel: id(channel)?, message })
}

fn page_of(path: &str) -> Option<AppPage> {
    let path = if path.len() > 1 { path.trim_end_matches('/') } else { path };
    let config = runtime_config();
    match path {
        routes::DISCOVER | "/channels/@discover" => config.discovery_available().then_some(AppPage::Discovery),
        "/channels/@premium" => (!config.is_self_hosted() || config.premium_enabled()).then_some(AppPage::Plutonium),
        routes::FAVORITES => Some(AppPage::Favorites),
        routes::ME => (!config.direct_messages_disabled()).then_some(AppPage::DirectMessages),
        _ => None,
    }
}

pub fn parse_app_page_link(url: &str) -> Option<AppPage> {
    if let Some(path) = app_route_path(url) {
        return page_of(path.split(['?', '#']).next()?);
    }
    let url = Address::parse(url).filter(|url| matches!(&*url.protocol, "http:" | "https:"))?;
    let page = page_of(&url.pathname)?;
    is_internal_channel_host(&url.host()).then_some(page)
}

/// Blocked people, apps and devices are sections of the account's tab.
fn account_section(name: &str) -> Option<&'static str> {
    match name {
        "authorized_apps" | "authorized-applications" | "security" | "devices" | "signed-in-devices" => Some("security"),
        "blocked_users" | "blocked-users" => Some("blocked_users"),
        _ => None,
    }
}

pub fn parse_user_settings_link(url: &str) -> Option<UserSettingsLink> {
    let path = app_route_path(url)?;
    let path = path.split('#').next()?;
    let (path, query) = path.split_once('?')?;
    if path.trim_end_matches('/') != "/settings/user" {
        return None;
    }
    let plain = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b));
    let value = |name: &str| query.split('&').filter_map(|pair| pair.split_once('=')).find(|(key, _)| *key == name).map(|(_, value)| value);
    let tab = value("tab").filter(|tab| plain(tab))?;
    let Some(tab) = USER_SETTINGS_TABS.iter().copied().find(|known| *known == tab) else {
        return Some(UserSettingsLink::default());
    };
    let section = value("section").filter(|section| plain(section));
    let nested = matches!(tab, "authorized_apps" | "blocked_users" | "devices").then_some(tab);
    Some(match nested.or(section).and_then(account_section) {
        Some(section) => UserSettingsLink { tab: Some("account_security"), section: Some(section.into()) },
        None => UserSettingsLink { tab: Some(tab), section: section.map(|section| section.to_owned().into()) },
    })
}

/// `InviteUtils.findInvite`: the code of the first invitation anywhere in the text.
pub fn find_invite(text: &str) -> Option<Str> {
    let mut bases = vec![runtime_config().invite_url_base().to_string()];
    if !runtime_config().is_self_hosted() {
        bases.extend(OFFICIAL_INVITE_BASES.iter().map(|base| base.to_string()));
    }
    bases.extend(page_host().map(|host| format!("{host}/invite")));
    find_code(text, &bases)
}

fn find_code(text: &str, bases: &[String]) -> Option<Str> {
    let lower = text.to_ascii_lowercase();
    let is_code = |c: char| c.is_ascii_alphanumeric() || c == '-';
    let code_at = |start: usize, path: &str| {
        let rest = &lower[start..];
        let rest = rest.strip_prefix("/#").and_then(|rest| rest.strip_prefix(path)).or_else(|| rest.strip_prefix(path))?;
        let rest = rest.strip_prefix('/')?;
        let from = text.len() - rest.len();
        let code: &str = text[from..].split(|c| !is_code(c)).next()?;
        (2..=32).contains(&code.len()).then_some((start, code))
    };
    let found = bases.iter().filter(|base| !base.is_empty()).flat_map(|base| {
        let base = base.trim_end_matches('/').to_ascii_lowercase();
        let (host, path) = base.split_at(base.find('/').unwrap_or(base.len()));
        lower.match_indices(host).filter_map(|(at, _)| code_at(at + host.len(), path)).collect::<Vec<_>>()
    });
    found.min_by_key(|(at, _)| *at).map(|(_, code)| code.to_owned().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places() {
        let link = |guild, channel, message: Option<u64>| Some(ChannelLink { guild, channel: Id(channel), message: message.map(Id) });
        assert_eq!(channel_link_of("/channels/5/3"), link(Some(Id(5)), 3, None));
        assert_eq!(channel_link_of("/channels/@me/3/4/"), link(None, 3, Some(4)));
        for no in ["/channels/@me", "/channels/5", "/channels/@favorites/3", "/channels/5/x", "/channels/5/3/0", "/channels/5/3/4/6", "/x/5/3"] {
            assert_eq!(channel_link_of(no), None, "{no}");
        }
    }

    #[test]
    fn settings() {
        let link = |tab, section: Option<&'static str>| Some(UserSettingsLink { tab, section: section.map(Str::Static) });
        assert_eq!(parse_user_settings_link("fluxer://settings/user?tab=appearance"), link(Some("appearance"), None));
        assert_eq!(parse_user_settings_link("Fluxer://-/settings/user/?tab=themes&section=a-b#x"), link(Some("themes"), Some("a-b")));
        assert_eq!(parse_user_settings_link("fluxer://settings/user?tab=devices"), link(Some("account_security"), Some("security")));
        assert_eq!(parse_user_settings_link("fluxer://settings/user?tab=nothing"), link(None, None));
        for no in ["fluxer://settings/user", "fluxer://settings/user?tab=a b", "fluxer://settings?tab=themes", "https://a.dk/settings/user?tab=themes"] {
            assert_eq!(parse_user_settings_link(no), None, "{no}");
        }
    }

    #[test]
    fn invitations() {
        let bases = ["relay.example:8080/invite".to_owned(), "fluxer.gg".to_owned()];
        let find = |text| find_code(text, &bases);
        assert_eq!(find("https://Relay.example:8080/Invite/aB-9?x"), Some("aB-9".into()));
        assert_eq!(find("see relay.example:8080/#/invite/abc and fluxer.gg/xyz"), Some("abc".into()));
        for no in ["https://relay.example/invite/abc", "fluxer.gg/a", "fluxer.gg/", "æfluxer.gg"] {
            assert_eq!(find(no), None, "{no}");
        }
        assert_eq!(find(&format!("fluxer.gg/{}", "a".repeat(33))), None);
    }
}
