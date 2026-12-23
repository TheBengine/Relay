// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/app/Routes.ts and app/router/RouterConstants.ts (the rest is in `state::navigation::routes`)

pub use state::navigation::routes::*;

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
pub const LEGACY_DISCOVER: &str = "/channels/@discover";
pub const BOOKMARKS: &str = "/bookmarks";
pub const MENTIONS: &str = "/mentions";
pub const NOTIFICATIONS: &str = "/notifications";
pub const YOU: &str = "/you";
pub const REPORT: &str = "/report";
pub const CONNECTION_CALLBACK: &str = "/connection-callback";
pub const USER_PROFILE: &str = "/users/:userId";
pub const NOT_FOUND: &str = "/__notfound";

pub fn is_special_page(pathname: &str) -> bool {
    [BOOKMARKS, MENTIONS, NOTIFICATIONS, YOU].contains(&pathname)
}

pub fn is_channel_route(pathname: &str) -> bool {
    let Some(root) = pathname.strip_prefix("/channels/").and_then(|rest| rest.split('/').next()) else { return false };
    !root.starts_with('@') || ["@me", "@favorites", "@explore", "@discover"].contains(&root)
}

/// These stay although somebody is signed in.
pub fn is_auto_redirect_exempt_path(pathname: &str) -> bool {
    [RESET_PASSWORD, AUTHORIZE_IP, EMAIL_REVERT, VERIFY_EMAIL, OAUTH_AUTHORIZE, SSO_CALLBACK, REPORT].contains(&pathname)
        || ["/invite/", "/gift/", "/theme/", "/oauth2/"].iter().any(|prefix| pathname.starts_with(prefix))
}

/// These need nobody to be signed in.
pub fn is_standalone_path(pathname: &str) -> bool {
    const PREFIXES: [&str; 15] = [
        LOGIN,
        REGISTER,
        FORGOT_PASSWORD,
        RESET_PASSWORD,
        RECOVER_ACCOUNT,
        VERIFY_EMAIL,
        AUTHORIZE_IP,
        EMAIL_REVERT,
        OAUTH_AUTHORIZE,
        SSO_CALLBACK,
        REPORT,
        CONNECTION_CALLBACK,
        "/invite/",
        "/gift/",
        "/theme/",
    ];
    pathname == NOT_FOUND || PREFIXES.iter().any(|prefix| pathname.starts_with(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_of_pages() {
        assert!(is_channel_route("/channels/@me/5") && is_channel_route("/channels/7"));
        assert!(!is_channel_route("/channels/@premium") && !is_channel_route("/you") && is_special_page("/you"));
        assert!(is_standalone_path("/login") && is_standalone_path("/invite/x") && !is_standalone_path("/channels/@me"));
        assert!(is_auto_redirect_exempt_path("/invite/x") && !is_auto_redirect_exempt_path("/login"));
    }
}
