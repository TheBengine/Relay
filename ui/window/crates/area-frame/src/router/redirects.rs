// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/app/router/policy/{AuthRouteRedirectPolicy,ShortLinkRouteEnterPolicy}.ts,
// features/auth/utils/SafeRedirect.ts and features/navigation/utils/DefaultLandingUtils.ts

// The session is known before the first page is drawn, so nothing here has to wait for it.

use super::routes;
use host::session::session;
use router::{document_url, Entered, RouteContext};
use state::runtime_config;
use view::dom;
use web_sys::UrlSearchParams;

const MAX_SAFE_REDIRECT_LENGTH: usize = 2048;

pub fn current_search() -> String {
    dom::window().location().search().unwrap_or_default()
}

/// A path of this window; anything that leads elsewhere is `None`.
pub fn safe_redirect_target(target: Option<&str>) -> Option<String> {
    let target = target?.trim();
    let elsewhere = !target.starts_with('/') || target.starts_with("//") || target.starts_with("/\\");
    if elsewhere || target.encode_utf16().count() > MAX_SAFE_REDIRECT_LENGTH || target.contains(['\r', '\n']) {
        return None;
    }
    let url = document_url(target).ok()?;
    let same = dom::window().location().origin().is_ok_and(|origin| origin == url.origin());
    same.then(|| url.pathname() + &url.search() + &url.hash())
}

fn asked_target() -> Option<String> {
    let asked = UrlSearchParams::new_with_str(&current_search()).ok()?.get("redirect_to");
    safe_redirect_target(asked.as_deref())
}

/// `/login?redirect_to=...`
pub fn login_path(redirect_to: &str) -> String {
    match UrlSearchParams::new() {
        Ok(params) => {
            params.set("redirect_to", redirect_to);
            format!("{}?{}", routes::LOGIN, String::from(params.to_string()))
        }
        Err(_) => routes::LOGIN.into(),
    }
}

pub fn default_landing_path() -> String {
    if !runtime_config().direct_messages_disabled() {
        return routes::ME.into();
    }
    let guilds = state::guild_list().guilds();
    if let Some(guild) = guilds.iter().find(|guild| !guild.unavailable) {
        return routes::guild_channel(guild.id, None).to_string();
    }
    let ready = host::gateway::connection().ready.get();
    match () {
        _ if ready && ui_base::accessibility::accessibility().show_favorites() => routes::FAVORITES,
        _ if ready && runtime_config().discovery_available() => routes::DISCOVER,
        _ => routes::ME,
    }
    .into()
}

/// A direct message where there are none, or the own notes.
pub fn redirects_direct_message(guild: Option<&str>, channel: Option<&str>) -> bool {
    let own = session().user_id().map(|id| id.to_string());
    guild == Some("@me")
        && match channel == own.as_deref() {
            true => !runtime_config().personal_notes_enabled(),
            false => runtime_config().direct_messages_disabled(),
        }
}

/// Where "Home" leads when notes are all there is.
pub fn personal_notes_home_path() -> Option<String> {
    let config = runtime_config();
    let only_notes = config.direct_messages_disabled() && config.friends_disabled() && config.personal_notes_enabled();
    session().user_id().filter(|_| only_notes).map(|own| routes::dm_channel(own).to_string())
}

pub fn enter_default_landing(_: &RouteContext) -> Entered {
    if session().is_authenticated() {
        Entered::redirect(default_landing_path())
    } else {
        Entered::redirect(routes::LOGIN)
    }
}

pub fn require_authentication(context: &RouteContext) -> Entered {
    let config = runtime_config();
    if session().is_authenticated() || config.get_snapshot_or_null().is_none() || config.requires_self_hosted_setup() {
        return Entered::Stay;
    }
    Entered::redirect(login_path(&(context.url.pathname() + &context.url.search())))
}

pub fn authenticated_login_entry(_: &RouteContext) -> Entered {
    if !session().is_authenticated() {
        return Entered::Stay;
    }
    Entered::redirect(asked_target().unwrap_or_else(|| routes::ME.into()))
}

/// Who is signed in goes home; everybody else sees the page.
pub fn home_when_authenticated(_: &RouteContext) -> Entered {
    if session().is_authenticated() {
        Entered::redirect(routes::ME)
    } else {
        Entered::Stay
    }
}

pub fn register_entry(context: &RouteContext) -> Entered {
    let identifier_first = runtime_config().get_snapshot_or_null().is_some_and(|known| known.features.identifier_first == Some(true));
    match identifier_first {
        true => Entered::redirect(format!("{}{}", routes::LOGIN, context.url.search())),
        false => Entered::Stay,
    }
}

/// `/invite/<code>` and the like: signed in it opens `accept` over the page behind.
pub fn short_link(param: &'static str, accept: fn(&str)) -> impl Fn(&RouteContext) -> Entered {
    move |context| {
        if !session().is_authenticated() {
            return Entered::Stay;
        }
        if let Some(value) = context.params.get(param).filter(|value| !value.is_empty()) {
            accept(value);
        }
        Entered::redirect(asked_target().unwrap_or_else(|| routes::ME.into()))
    }
}
