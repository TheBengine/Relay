// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/{InAppLinkUtils.tsx,MessageNavigator.ts},
// features/navigation/utils/{DeepLinkUtils,AppPageLinks}.ts and the presses of MentionRenderer.tsx

//! Where a link, a mention or a message's address leads inside the window.
//! Without gifts, the shop, developer tools and other people's apps, which Relay does not have.

use super::routes;
use base::{tr, Id, Str};
use host::session::session;
use state::app::network_origin::Address;
use state::channel::link_channel_commands::{open_link_channel, OpenLinkChannelOptions};
use state::navigation::app_links::{self, AppPage, ChannelLink, UserSettingsLink};
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands;
use state::slots::{self, ChannelGate, ErrorDialog, InAppLink, OpenChannel};
use state::{channels, navigation, Channel};
use std::rc::Rc;
use view::Callback;

pub fn show_channel_access_denied() {
    slots::ERROR_DIALOG.call(ErrorDialog {
        title: tr!("Channel access denied"),
        message: tr!("You do not have access to the channel where this message was sent."),
    });
}

fn show_link_unavailable() {
    slots::ERROR_DIALOG
        .call(ErrorDialog { title: tr!("Link unavailable"), message: tr!("This link is not available for your account.") });
}

/// `goToMessage`. The way back and the flash come with the pending jump, once messages keep one.
pub fn go_to_message(channel: Id, message: Id) {
    let guild = channels().get_channel(channel).and_then(|channel| channel.guild_id).unwrap_or(Id::ME);
    let is_same_channel = navigation().channel_id() == Some(channel);
    let mode = if is_same_channel { NavigationMode::Replace } else { NavigationMode::Push };
    navigation_commands::navigate_to_message(Some(guild), channel, message, mode);
}

/// Asks first where a channel is for adults only. Nobody to ask: the page of the channel does it.
fn past_gate(channel: &Channel, guild: Option<Id>, go: impl Fn() + 'static) {
    let guild = channel.guild_id.or(guild);
    let has_gate = state::guild_mature_content_agree().should_show_gate(Some(channel.id), guild);
    if has_gate && slots::ASK_CHANNEL_GATE.is_filled() {
        slots::ASK_CHANNEL_GATE.call(ChannelGate { channel: channel.id, guild, on_confirm: Callback::new(move |()| go()) });
    } else {
        go();
    }
}

fn go_to_channel(channel: Rc<Channel>, guild: Option<Id>, message: Option<Id>) {
    let target = channel.clone();
    past_gate(&target, guild, move || {
        if open_link_channel(&channel, OpenLinkChannelOptions { skip_gate: true }) {
            return;
        }
        match message {
            Some(message) => go_to_message(channel.id, message),
            None => navigation_commands::select_channel(guild, Some(channel.id), None, NavigationMode::Push),
        }
    });
}

pub fn open_channel(to: OpenChannel) {
    rx::untracked(|| match channels().get_channel(to.channel) {
        None => show_channel_access_denied(),
        Some(channel) => {
            let guild = channel.guild_id;
            go_to_channel(channel, guild, to.message);
        }
    });
}

pub fn navigate_to_app_page(page: AppPage) {
    match page {
        AppPage::Discovery => navigation().navigate_to_discover(NavigationMode::Push),
        AppPage::Favorites => navigation().navigate_to_favorites(None, None, NavigationMode::Push),
        AppPage::DirectMessages => navigation().navigate_to_dm(None, None, NavigationMode::Push),
        AppPage::Plutonium => (),
    }
}

/// What an address of the window itself asks for: `/invite/x`, `fluxer://users/5`, `/channels/@me`.
#[derive(Clone, Debug, PartialEq)]
enum DeepLink {
    Invite { code: Str, prefers_login: bool },
    User(Str),
    Theme(Str),
    Settings(UserSettingsLink),
    Page(AppPage),
    Route(Str),
}

/// The path with what follows it; `None` for addresses of other places.
fn route_path(url: &str) -> Option<String> {
    if url.contains(['"', '\'', '<', '>', '\\', '|', '\t', '\r', '\n']) {
        return None;
    }
    if url.starts_with('/') {
        return Some(url.to_owned());
    }
    if !app_links::is_app_protocol_url(url) {
        return None;
    }
    let path = url.split_once("://")?.1;
    let path = path.strip_prefix("-/").unwrap_or(path);
    Some(format!("/{}", path.trim_start_matches('/')))
}

fn parse_deep_link(url: &str) -> Option<DeepLink> {
    let path = route_path(url)?;
    let (place, query) = path.split_once('?').unwrap_or((&path, ""));
    let mut parts = place.split('#').next()?.split('/').filter(|part| !part.is_empty());
    let (first, second, third) = (parts.next(), parts.next(), parts.next());
    let owned = |text: &str| Str::from(text.to_owned());
    match (first, second) {
        (Some("invite"), Some(code)) => {
            let prefers_login = third == Some("login") || query.contains("login=1") || query.contains("action=login");
            return Some(DeepLink::Invite { code: owned(code), prefers_login });
        }
        (Some("users"), Some(user)) => return Some(DeepLink::User(owned(user))),
        (Some("theme"), Some(theme)) => return Some(DeepLink::Theme(owned(theme))),
        _ => (),
    }
    let as_app_url = format!("fluxer://-{path}");
    if let Some(settings) = app_links::parse_user_settings_link(&as_app_url) {
        return Some(DeepLink::Settings(settings));
    }
    if let Some(page) = app_links::parse_app_page_link(&as_app_url) {
        return Some(DeepLink::Page(page));
    }
    (place == routes::ME || place.starts_with("/channels/")).then(|| DeepLink::Route(path.into()))
}

/// `handleDeepLinkUrl`: false when the address means nothing here.
pub fn handle_deep_link(url: &str) -> bool {
    let Some(target) = parse_deep_link(url) else { return false };
    let is_signed_in = rx::untracked(|| session().is_authenticated());
    match target {
        DeepLink::Invite { code, .. } if is_signed_in => {
            slots::ACCEPT_INVITE.call(code);
            router::transition_to(routes::ME);
        }
        DeepLink::Invite { code, prefers_login } => {
            router::transition_to(&format!("/invite/{code}{}", if prefers_login { "/login" } else { "" }));
        }
        DeepLink::Theme(theme) if is_signed_in => slots::OPEN_SHARED_THEME.call(theme),
        DeepLink::Theme(theme) => router::transition_to(&format!("/theme/{theme}")),
        DeepLink::User(user) if is_signed_in => {
            router::transition_to(routes::ME);
            if let Some(user) = Id::parse(&user).filter(|user| user.is_snowflake()) {
                slots::OPEN_LINKED_PROFILE.call(user);
            }
        }
        DeepLink::User(user) => router::transition_to(&format!("{}?redirect_to=%2Fusers%2F{user}", routes::LOGIN)),
        DeepLink::Settings(settings) if is_signed_in => slots::OPEN_USER_SETTINGS.call(settings.tab),
        DeepLink::Page(page) if is_signed_in => navigate_to_app_page(page),
        DeepLink::Settings(_) | DeepLink::Page(_) => router::transition_to(routes::LOGIN),
        DeepLink::Route(path) => router::transition_to(&path),
    }
    true
}

/// `/<place>/<name>` at a host of this window, or under `fluxer://`.
fn named_place(url: &str, place: &str) -> Option<Str> {
    let path = match Address::parse(url).filter(|url| matches!(&*url.protocol, "http:" | "https:")) {
        Some(url) if app_links::is_internal_channel_host(&url.host()) => url.pathname,
        Some(_) => return None,
        None => route_path(url)?.split(['?', '#']).next()?.to_owned(),
    };
    let mut parts = path.split('/').filter(|part| !part.is_empty());
    let name = parts.next().filter(|first| *first == place).and(parts.next())?;
    parts.next().is_none().then(|| name.to_owned().into())
}

/// `getInAppLinkAction`; `None` belongs to the browser.
pub fn get_in_app_link_action(link: InAppLink) -> Option<Callback> {
    let does = |run: Rc<dyn Fn()>| Some(Callback::new(move |()| run()));
    let InAppLink { url, guild: _, back } = link;
    if let Some(user) = named_place(&url, "users").and_then(|user| Id::parse(&user)).filter(|user| user.is_snowflake()) {
        return does(Rc::new(move || slots::OPEN_LINKED_PROFILE.call(user)));
    }
    if let Some(ChannelLink { channel, message, .. }) = app_links::parse_channel_link(&url) {
        return does(Rc::new(move || open_channel(OpenChannel { channel, message, back, mention: false, shift: false })));
    }
    if let Some(page) = app_links::parse_app_page_link(&url).filter(|page| *page != AppPage::Plutonium) {
        return does(Rc::new(move || navigate_to_app_page(page)));
    }
    if app_links::is_app_protocol_url(&url) {
        return does(Rc::new(move || {
            if !handle_deep_link(&url) {
                show_link_unavailable();
            }
        }));
    }
    if let Some(code) = app_links::find_invite(&url) {
        return does(Rc::new(move || slots::ACCEPT_INVITE.call(code.clone())));
    }
    if let Some(theme) = named_place(&url, "theme") {
        return does(Rc::new(move || slots::OPEN_SHARED_THEME.call(theme.clone())));
    }
    None
}

/// `openInAppOrExternalUrl`
pub fn open_in_app_or_external_url(url: Str, guild: Option<Id>) {
    match get_in_app_link_action(InAppLink { url: url.clone(), guild, back: (None, None) }) {
        Some(action) => action.call(()),
        None => slots::WARN_OF_LINK.call(url),
    }
}

pub fn register() {
    slots::OPEN_CHANNEL.fill(open_channel);
    slots::SHOW_ACCESS_DENIED.fill(|()| show_channel_access_denied());
    slots::IN_APP_LINK.fill(get_in_app_link_action);
    slots::OPEN_LINK.fill(|link| open_in_app_or_external_url(link.url, link.guild_id));
    slots::OPEN_DEEP_LINK.fill(|url| {
        handle_deep_link(&url);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_links() {
        let invite = |code: &'static str, prefers_login| Some(DeepLink::Invite { code: code.into(), prefers_login });
        assert_eq!(parse_deep_link("/invite/abc"), invite("abc", false));
        assert_eq!(parse_deep_link("fluxer://invite/abc/login"), invite("abc", true));
        assert_eq!(parse_deep_link("Fluxer://-/invite/abc?login=1"), invite("abc", true));
        assert_eq!(parse_deep_link("/users/5"), Some(DeepLink::User("5".into())));
        assert_eq!(parse_deep_link("/channels/5/6?x"), Some(DeepLink::Route("/channels/5/6?x".into())));
        assert_eq!(parse_deep_link("/channels/@favorites"), Some(DeepLink::Page(AppPage::Favorites)));
        assert!(matches!(parse_deep_link("/settings/user?tab=themes"), Some(DeepLink::Settings(_))));
        for no in ["https://x.dk/invite/abc", "/invite", "/other", "/invite/a\"b", ""] {
            assert_eq!(parse_deep_link(no), None, "{no}");
        }
    }
}
