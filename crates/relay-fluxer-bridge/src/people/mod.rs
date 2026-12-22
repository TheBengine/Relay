//! People and personal space: friends and requests, blocking, direct
//! messages and groups, presence and custom status, profiles, avatars and
//! banners, sign-in and sessions, and the ordinary user settings. The
//! mentions inbox and read states belong to the messaging area.
//!
//! The mapping is written down in `docs/fluxer-ui/people-mapping.md`. Where
//! Relay and Fluxer differ, Relay's behaviour wins: groups are joined by
//! invitation, a Friends-service DM needs an accepted friend, presence is set
//! per server, and settings, notes and pinned DMs stay on this PC.
//!
//! Pure layer only: Relay types in, Fluxer JSON or a [`Plan`] out. The wiring
//! in `crates/relay-client/src/fluxer_bridge/people.rs` turns plans into
//! `network::Command`s.

pub mod auth;
pub mod channels;
pub mod local;
pub mod presence;
pub mod relationships;
pub mod routes;
pub mod users;

#[cfg(test)]
mod tests;

use crate::ids::Kind;
use crate::Ids;
use relay_protocol::{Bootstrap, User};

pub use local::Local;
pub use routes::{route, AvatarChange, Method, Plan, ProfileEdit, RelayCall, Then};

/// The Friends service advertises this capability; community servers do not.
pub const FRIENDS_SERVICE: &str = "people-v1";
/// Community servers with friends, blocks and presence.
pub const SOCIAL: &str = "social-v1";

/// What the people area reads: the last bootstrap of every Relay server the
/// person is signed in to, the person's own Fluxer user id, and the local file.
pub struct View<'a> {
    /// The Friends service (if signed in) and every community server.
    pub servers: Vec<&'a Bootstrap>,
    /// The one snowflake every per-server id of the person maps to.
    pub own_user: String,
    /// Used as the first-seen time of new ids and relationships.
    pub now_ms: u64,
    pub local: &'a Local,
}

impl<'a> View<'a> {
    /// The same view over a changed local file.
    pub fn with_local<'b>(&self, local: &'b Local) -> View<'b>
    where
        'a: 'b,
    {
        View {
            servers: self.servers.clone(),
            own_user: self.own_user.clone(),
            now_ms: self.now_ms,
            local,
        }
    }

    pub fn friends_service(&self) -> Option<&'a Bootstrap> {
        self.servers.iter().copied().find(|b| is_friends_service(b))
    }

    pub fn server(&self, server_id: &str) -> Option<&'a Bootstrap> {
        self.servers
            .iter()
            .copied()
            .find(|b| b.server_id == server_id)
    }

    /// Servers in the order the person meets them: the Friends service first,
    /// then communities in the order given.
    pub fn ordered(&self) -> Vec<&'a Bootstrap> {
        let mut out: Vec<_> = self.friends_service().into_iter().collect();
        out.extend(
            self.servers
                .iter()
                .copied()
                .filter(|b| !is_friends_service(b)),
        );
        out
    }

    /// The Fluxer user id for a Relay user on one server.
    pub fn user_id(&self, ids: &mut dyn Ids, server_id: &str, user_id: &str) -> String {
        if self.server(server_id).is_some_and(|b| b.user.id == user_id) {
            return self.own_user.clone();
        }
        ids.snowflake(Kind::User, &user_key(server_id, user_id), self.now_ms)
    }

    /// The Relay server and user behind a Fluxer user id. `None` for the person
    /// themselves and for ids the bridge never handed out.
    pub fn relay_user(&self, ids: &dyn Ids, snowflake: &str) -> Option<(String, String)> {
        let key = ids.relay_id(Kind::User, snowflake)?;
        let (server, user) = key.split_once('/')?;
        Some((server.to_owned(), user.to_owned()))
    }

    /// A known user on a server: a member, or the person themselves.
    pub fn member(&self, server_id: &str, user_id: &str) -> Option<&'a User> {
        let b = self.server(server_id)?;
        if b.user.id == user_id {
            return Some(&b.user);
        }
        b.members.iter().find(|u| u.id == user_id)
    }
}

/// A notification the page asks Relay to show, cleaned: control characters
/// dropped (line breaks kept), title and body cut to what Windows shows.
/// `None` when the title is empty or the address is not inside the page.
pub fn notification(
    title: &str,
    body: &str,
    url: Option<&str>,
) -> Option<(String, String, String)> {
    let clean = |text: &str, limit: usize| -> String {
        text.chars()
            .filter(|c| !c.is_control() || *c == '\n')
            .take(limit)
            .collect()
    };
    let title = clean(title, 128);
    if title.trim().is_empty() {
        return None;
    }
    let url = url.unwrap_or_default();
    let inside = url.is_empty()
        || (url.len() <= 512
            && url.starts_with('/')
            && !url.starts_with("//")
            && url
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/@-_.?=&".contains(&b)));
    inside.then(|| (title, clean(body, 256), url.to_owned()))
}

pub fn is_friends_service(bootstrap: &Bootstrap) -> bool {
    bootstrap.capabilities.iter().any(|c| c == FRIENDS_SERVICE)
}

pub fn has_social(bootstrap: &Bootstrap) -> bool {
    bootstrap.capabilities.iter().any(|c| c == SOCIAL)
}

pub fn user_key(server_id: &str, user_id: &str) -> String {
    format!("{server_id}/{user_id}")
}

/// Milliseconds since 1970 as Fluxer's ISO 8601 form, `2026-12-11T12:00:00.000Z`.
pub fn iso(ms: u64) -> String {
    let days = (ms / 86_400_000) as i64;
    let rest = ms % 86_400_000;
    // Howard Hinnant's civil-from-days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1_000 % 60,
        rest % 1_000
    )
}

/// An ISO 8601 time (Fluxer's, or Relay's `2026-12-11 12:00:00` form) back to
/// milliseconds since 1970. `None` for anything else.
pub fn parse_iso(text: &str) -> Option<u64> {
    let b = text.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || !matches!(b[10], b'T' | b' ') {
        return None;
    }
    let n = |range: std::ops::Range<usize>| text.get(range)?.parse::<i64>().ok();
    let (year, month, day) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let (hour, minute, second) = (n(11..13)?, n(14..16)?, n(17..19)?);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let mut millis = 0;
    let mut rest = &text[19..];
    if let Some(fraction) = rest.strip_prefix('.') {
        let digits: String = fraction.chars().take_while(char::is_ascii_digit).collect();
        rest = &fraction[digits.len()..];
        millis = format!("{digits:0<3}")[..3].parse::<i64>().ok()?;
    }
    let offset_minutes = match rest {
        "" | "Z" | "z" => 0,
        _ => {
            let sign = match rest.as_bytes()[0] {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let hours = rest.get(1..3)?.parse::<i64>().ok()?;
            let minutes = rest.get(rest.len() - 2..)?.parse::<i64>().ok()?;
            sign * (hours * 60 + minutes)
        }
    };
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let ms = ((days * 86_400 + hour * 3_600 + minute * 60 + second - offset_minutes * 60) * 1_000)
        + millis;
    u64::try_from(ms).ok()
}

/// `direct_targets::actionable` in the Windows app, kept identical: on the
/// Friends service only an accepted, unblocked friend can be messaged; on a
/// community any other member.
pub fn can_message(bootstrap: &Bootstrap, peer: &str) -> bool {
    if peer == bootstrap.user.id {
        return false;
    }
    if !is_friends_service(bootstrap) {
        return true;
    }
    bootstrap.social.friends.iter().any(|id| id == peer)
        && !bootstrap.social.blocked.iter().any(|id| id == peer)
}

/// Add this area's READY fields. Called after the foundation filled `user`
/// and `guilds`. `read_states` for DMs are added by the messaging area,
/// which knows how Relay sequences map to message ids.
pub fn ready(ids: &mut dyn Ids, view: &View, ready: &mut serde_json::Value) {
    use serde_json::{json, Value};
    let relationships = relationships::list(ids, view);
    let private_channels = channels::list(ids, view);
    let presences = presence::list(ids, view);
    let own = presence::own(view);
    let settings = view.local.user_settings(
        own.map(|p| presence::to_fluxer(&p.status))
            .unwrap_or("online"),
        own.map(presence::custom_status).unwrap_or(Value::Null),
    );
    let mut guild_settings: Vec<Value> = view
        .local
        .guild_settings
        .keys()
        .map(|guild| view.local.guild_settings(guild))
        .collect();
    if !view.local.guild_settings.contains_key("@me") {
        guild_settings.push(view.local.guild_settings("@me"));
    }
    // Everyone named in a relationship or a private channel, so the client
    // can draw them before it asks for anything else.
    let mut users: std::collections::BTreeMap<String, Value> = Default::default();
    for row in &relationships {
        if let Some(id) = row["user"]["id"].as_str() {
            users.insert(id.to_owned(), row["user"].clone());
        }
    }
    for channel in &private_channels {
        for user in channel["recipients"].as_array().into_iter().flatten() {
            if let Some(id) = user["id"].as_str() {
                users.insert(id.to_owned(), user.clone());
            }
        }
    }
    // The own user's account fields, which only this area knows. Without them
    // the client takes the account for one without a password or a profile.
    let own_server = view
        .friends_service()
        .or_else(|| view.servers.first().copied());
    if let (Some(user), Some(server)) = (
        ready.get_mut("user").and_then(Value::as_object_mut),
        own_server,
    ) {
        if let Value::Object(account) = users::private(ids, view, server, false) {
            for (key, value) in account {
                user.entry(key).or_insert(value);
            }
        }
    }
    let Some(target) = ready.as_object_mut() else {
        return;
    };
    target.insert("relationships".into(), Value::Array(relationships));
    target.insert("private_channels".into(), Value::Array(private_channels));
    target.insert("presences".into(), Value::Array(presences));
    target.insert("user_settings".into(), settings);
    target.insert("user_guild_settings".into(), Value::Array(guild_settings));
    target.insert("notes".into(), json!(view.local.notes));
    target.insert("pinned_dms".into(), json!(view.local.pinned_dms));
    target.insert("users".into(), Value::Array(users.into_values().collect()));
}
