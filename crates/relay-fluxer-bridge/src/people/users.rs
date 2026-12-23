//! Relay users and profiles as Fluxer users.
//!
//! Avatars and banners are named by a hash that changes when the picture
//! does: Relay's profile `version` (avatar) or asset `version` (banner), in
//! hex. The media route serves `avatars/<user>/<hash>.webp` from
//! `Command::FetchAvatar` and `banners/<user>/<hash>.webp` from
//! `Command::FetchAsset`, see [`media_request`].

use super::View;
use crate::Ids;
use relay_protocol::{Bootstrap, User};
use serde_json::{json, Value};

/// `UserPartialResponse`: what the client needs for every person it shows.
pub fn partial(ids: &mut dyn Ids, view: &View, server_id: &str, user: &User) -> Value {
    let display = user.profile.display_name.trim();
    json!({
        "id": view.user_id(ids, server_id, &user.id),
        "username": user.username,
        "discriminator": "0000",
        "global_name": if display.is_empty() { Value::Null } else { json!(display) },
        // Served on the media route (`avatars/<user>/<hash>`), see
        // `media_request`; the hash changes with each new picture.
        "avatar": avatar_hash(user),
        "avatar_color": Value::Null,
        "flags": 0,
    })
}

pub fn avatar_hash(user: &User) -> Value {
    match user.profile.avatar_url {
        Some(_) => json!(format!("{:x}", user.profile.version.max(1))),
        None => Value::Null,
    }
}

/// The banner hash, when the person uploaded a profile banner on this server.
pub fn banner_hash(bootstrap: &Bootstrap, user_id: &str) -> Value {
    bootstrap
        .assets
        .iter()
        .find(|a| a.kind == "profile_banner" && a.owner_id == user_id)
        .map(|a| json!(format!("{:x}", a.version.max(1))))
        .unwrap_or(Value::Null)
}

fn non_empty(text: &str) -> Value {
    if text.trim().is_empty() {
        Value::Null
    } else {
        json!(text)
    }
}

/// `READY.user` and `GET /users/@me`: the person's own account. Fields Relay
/// has no counterpart for get fixed values that keep Fluxer's account,
/// premium and verification prompts quiet.
pub fn private(ids: &mut dyn Ids, view: &View, server: &Bootstrap, mfa_enabled: bool) -> Value {
    let user = &server.user;
    let mut value = partial(ids, view, &server.server_id, user);
    let extra = json!({
        "email": Value::Null,
        "email_bounced": false,
        "verified": true,
        "mfa_enabled": mfa_enabled,
        // Fluxer's `UserAuthenticatorTypes.TOTP` is 0. Relay's passkeys are
        // Windows Hello in Rust, not browser WebAuthn, so 2 is never sent.
        "authenticator_types": if mfa_enabled { json!([0]) } else { json!([]) },
        "has_verified_phone": false,
        "bio": non_empty(&user.profile.bio),
        "pronouns": non_empty(&user.profile.appearance.pronouns),
        "accent_color": user.profile.appearance.accent,
        "banner": banner_hash(server, &user.id),
        "banner_color": user.profile.appearance.banner,
        "mention_flags": view.local.reply_mention("@me"),
        "is_staff": false,
        "acls": [],
        "traits": [],
        "premium_type": Value::Null,
        "premium_since": Value::Null,
        "premium_until": Value::Null,
        "premium_will_cancel": false,
        "premium_billing_cycle": Value::Null,
        "premium_lifetime_sequence": Value::Null,
        "premium_badge_hidden": true,
        "premium_badge_masked": false,
        "premium_badge_timestamp_hidden": true,
        "premium_badge_sequence_hidden": true,
        "premium_purchase_disabled": true,
        "premium_enabled_override": false,
        "premium_perks_disabled": true,
        "password_last_changed_at": Value::Null,
        "required_actions": [],
        "nsfw_allowed": true,
        "has_dismissed_premium_onboarding": true,
        "has_ever_purchased": false,
        "has_unread_gift_inventory": false,
        "unread_gift_inventory_count": 0,
        "pending_bulk_message_deletion": Value::Null,
        "account_tier": "verified",
        "has_password": true,
    });
    if let (Some(target), Value::Object(extra)) = (value.as_object_mut(), extra) {
        target.extend(extra);
    }
    value
}

/// `GET /users/{id}/profile`. `mutual_guilds` are the Fluxer guild ids of
/// communities both people are in; Relay keeps other people's friend lists
/// private, so `mutual_friends` is always empty.
pub fn profile(
    ids: &mut dyn Ids,
    view: &View,
    server: &Bootstrap,
    user: &User,
    mutual_guilds: &[String],
) -> Value {
    let appearance = &user.profile.appearance;
    json!({
        "user": partial(ids, view, &server.server_id, user),
        "user_profile": {
            "bio": non_empty(&user.profile.bio),
            "pronouns": non_empty(&appearance.pronouns),
            "banner": banner_hash(server, &user.id),
            "banner_color": appearance.banner,
            "accent_color": appearance.accent,
        },
        "guild_member": Value::Null,
        "guild_member_profile": Value::Null,
        "premium_type": Value::Null,
        "premium_since": Value::Null,
        "profile_badges": [],
        "mutual_friends": [],
        "mutual_guilds": mutual_guilds.iter().map(|id| json!({"id": id, "nick": Value::Null})).collect::<Vec<_>>(),
        "connected_accounts": [],
        "timezone_offset": Value::Null,
    })
}

/// A picture the client asked for on the media endpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Media {
    /// Answer with `Command::FetchAvatar` for this user.
    Avatar { server_id: String, user_id: String },
    /// Answer with `Command::FetchAsset` for this person's profile banner.
    Banner { server_id: String, user_id: String },
}

/// Match `avatars/<user>/<hash>.<ext>` and `banners/<user>/<hash>.<ext>` on
/// the media endpoint. The hash is not checked: the newest picture is served.
pub fn media_request(ids: &dyn Ids, view: &View, path: &str) -> Option<Media> {
    let mut parts = path.trim_start_matches('/').split('/');
    let (kind, user, file) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || !file.contains('.') {
        return None;
    }
    let (server_id, user_id) = if user == view.own_user {
        let server = view
            .friends_service()
            .or_else(|| view.servers.first().copied())?;
        (server.server_id.clone(), server.user.id.clone())
    } else {
        view.relay_user(ids, user)?
    };
    match kind {
        "avatars" => Some(Media::Avatar { server_id, user_id }),
        "banners" => Some(Media::Banner { server_id, user_id }),
        _ => None,
    }
}
