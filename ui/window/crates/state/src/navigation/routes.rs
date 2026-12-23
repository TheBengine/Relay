// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/app/Routes.ts (without the addresses of Fluxer's own website)

//! The addresses of the window's pages.

use base::Id;

pub const HOME: &str = "/";
pub const APP: &str = "/app";
pub const LOGIN: &str = "/login";
pub const REGISTER: &str = "/register";
pub const FORGOT_PASSWORD: &str = "/forgot";
pub const RESET_PASSWORD: &str = "/reset";
pub const RECOVER_ACCOUNT: &str = "/recover";
pub const VERIFY_EMAIL: &str = "/verify";
pub const AUTHORIZE_IP: &str = "/authorize-ip";
pub const EMAIL_REVERT: &str = "/wasntme";
pub const PENDING: &str = "/pending";
pub const OAUTH_AUTHORIZE: &str = "/oauth2/authorize";
pub const SSO_CALLBACK: &str = "/auth/sso/callback";
pub const INVITE_REGISTER: &str = "/invite/:code";
pub const INVITE_LOGIN: &str = "/invite/:code/login";
pub const THEME_REGISTER: &str = "/theme/:themeId";
pub const THEME_LOGIN: &str = "/theme/:themeId/login";
pub const ME: &str = "/channels/@me";
pub const FAVORITES: &str = "/channels/@favorites";
pub const DISCOVER: &str = "/channels/@explore";
pub const LEGACY_DISCOVER: &str = "/channels/@discover";
pub const BOOKMARKS: &str = "/bookmarks";
pub const MENTIONS: &str = "/mentions";
pub const NOTIFICATIONS: &str = "/notifications";
pub const YOU: &str = "/you";
pub const REPORT: &str = "/report";
pub const CONNECTION_CALLBACK: &str = "/connection-callback";
pub const USER_PROFILE: &str = "/users/:userId";

const CHANNEL_SCOPE_ROOTS: [&str; 4] = ["@me", "@favorites", "@explore", "@discover"];

fn channels_root(pathname: &str) -> Option<&str> {
    pathname.strip_prefix("/channels/")?.split('/').next()
}

pub fn dm_channel(channel: Id) -> String {
    format!("{ME}/{channel}")
}
pub fn favorites_channel(channel: Id) -> String {
    format!("{FAVORITES}/{channel}")
}
pub fn guild_members(guild: Id) -> String {
    format!("/channels/{guild}/members")
}
pub fn guild_roles(guild: Id) -> String {
    format!("/channels/{guild}/roles")
}
pub fn guild_channel(guild: Id, channel: Option<Id>) -> String {
    match channel {
        Some(channel) => format!("/channels/{guild}/{channel}"),
        None => format!("/channels/{guild}"),
    }
}
pub fn channel_message(guild: Id, channel: Id, message: Id) -> String {
    format!("/channels/{guild}/{channel}/{message}")
}
pub fn thread_panel(guild: Id, channel: Id, thread: Id, message: Option<Id>) -> String {
    let panel = format!("/channels/{guild}/{channel}/threads/{thread}");
    message.map_or(panel.clone(), |message| format!("{panel}/{message}"))
}
pub fn dm_channel_message(channel: Id, message: Id) -> String {
    format!("{ME}/{channel}/{message}")
}
pub fn favorites_channel_message(channel: Id, message: Id) -> String {
    format!("{FAVORITES}/{channel}/{message}")
}
pub fn invite_login(code: &str) -> String {
    format!("/invite/{code}/login")
}
pub fn user_profile(user: Id) -> String {
    format!("/users/{user}")
}

pub fn is_special_page(pathname: &str) -> bool {
    [BOOKMARKS, MENTIONS, NOTIFICATIONS, YOU].contains(&pathname)
}
pub fn is_dm_route(pathname: &str) -> bool {
    pathname.starts_with(ME)
}
pub fn is_home_route(pathname: &str) -> bool {
    is_dm_route(pathname) || is_special_page(pathname)
}
pub fn is_favorites_route(pathname: &str) -> bool {
    pathname.starts_with(FAVORITES)
}
pub fn is_discover_route(pathname: &str) -> bool {
    pathname.starts_with(DISCOVER) || pathname.starts_with(LEGACY_DISCOVER)
}
pub fn is_channel_route(pathname: &str) -> bool {
    channels_root(pathname).is_some_and(|root| !root.starts_with('@') || CHANNEL_SCOPE_ROOTS.contains(&root))
}
pub fn is_guild_channel_route(pathname: &str) -> bool {
    channels_root(pathname).is_some_and(|root| !root.starts_with('@'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_of_pages() {
        assert!(is_channel_route("/channels/@me/5") && is_channel_route("/channels/7") && !is_channel_route("/channels/@premium"));
        assert!(is_guild_channel_route("/channels/7/5") && !is_guild_channel_route(ME) && !is_guild_channel_route("/login"));
        assert!(is_home_route("/bookmarks") && !is_home_route("/channels/7"));
    }
}
