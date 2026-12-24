// SPDX-License-Identifier: AGPL-3.0-or-later

//! The objects as the server writes them, in full and in part (updates).
//!
//! One struct per object: every key that may be missing is a [`Field`], and
//! keys nobody reads are not listed. `state` makes its records from these.

mod channel;
mod field;
mod guild;
mod message;
mod other;
mod people;
mod profile;
mod settings;
mod when;

pub use channel::*;
pub use field::Field;
pub use guild::*;
pub use message::*;
pub use other::*;
pub use people::*;
pub use profile::*;
pub use settings::*;
pub(crate) use when::days;
pub use when::When;

/// Structs of the wire: every key has a default, unknown keys are passed over,
/// absent fields are not written.
macro_rules! wire {
    ($($(#[$meta:meta])* pub struct $name:ident { $($(#[$inner:meta])* $key:ident: $ty:ty,)* })*) => {$(
        $(#[$meta])*
        #[derive(Clone, Debug, Default, PartialEq, ::serde::Deserialize)]
        #[serde(default)]
        pub struct $name { $($(#[$inner])* pub $key: $ty,)* }

        impl ::serde::Serialize for $name {
            fn serialize<S: ::serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
                use ::serde::ser::SerializeMap;
                #[allow(unused_imports)]
                use $crate::wire::{Always as _, Maybe as _};
                let mut map = to.serialize_map(None)?;
                $(if (&$crate::wire::Written(&self.$key)).is_written() {
                    map.serialize_entry(stringify!($key).trim_start_matches("r#"), &self.$key)?;
                })*
                map.end()
            }
        }
    )*};
}
use wire;

/// Picks, by type, whether a key is written: an absent `Field` is not.
#[doc(hidden)]
pub struct Written<'a, T>(pub &'a T);
#[doc(hidden)]
pub trait Maybe {
    fn is_written(&self) -> bool;
}
#[doc(hidden)]
pub trait Always {
    fn is_written(&self) -> bool;
}
impl<T> Maybe for Written<'_, Field<T>> {
    fn is_written(&self) -> bool {
        self.0.is_present()
    }
}
impl<T> Always for &Written<'_, T> {
    fn is_written(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Id;

    #[test]
    fn missing_null_and_there() {
        let user: User =
            serde_json::from_str(r#"{"id":"5","username":"a","avatar":null,"new_key":[1]}"#)
                .unwrap();
        assert_eq!((user.id, user.username.or("".into())), (Id(5), "a".into()));
        assert_eq!(
            (&user.avatar, &user.global_name),
            (&Field::Null, &Field::Absent)
        );
        assert_eq!(
            serde_json::to_string(&user).unwrap(),
            r#"{"id":"5","username":"a","avatar":null}"#
        );
    }

    #[test]
    fn a_message_with_everything() {
        let text = r#"{"id":"9","channel_id":"8","author":{"id":"5","username":"a"},"type":19,"flags":0,"pinned":false,
            "mention_everyone":false,"content":"x","timestamp":"2026-12-23T06:00:00.250Z","mentions":[{"id":"6","username":"b"}],
            "embeds":[{"type":"rich","title":"t","fields":[{"name":"n","value":"v","inline":true}],"image":{"url":"u","flags":0}}],
            "attachments":[{"id":"1","filename":"f","size":3,"url":null,"flags":0}],
            "reactions":[{"emoji":{"id":null,"name":"👍"},"count":2,"me":true}],
            "referenced_message":{"id":"7","channel_id":"8","author":{"id":"6"},"type":0,"content":"y","timestamp":"2026-12-23T05:00:00Z"},
            "poll":{"question":{"text":"q"},"answers":[{"answer_id":1,"poll_media":{"text":"a"}}],"expiry":"2026-12-24T00:00:00Z",
            "allow_multiselect":false,"anonymous_voting":false,"layout_type":1,"results":{"is_finalized":false,"answer_counts":[{"id":1,"count":2,"me_voted":true}]}},
            "relay":{"protection":"protected"}}"#;
        let message: Message = serde_json::from_str(text).unwrap();
        assert_eq!(message.timestamp.value().unwrap().ms(), 1_798_005_600_250.0);
        assert_eq!(
            message
                .referenced_message
                .value()
                .unwrap()
                .content
                .or("".into()),
            "y"
        );
        let again: Message =
            serde_json::from_str(&serde_json::to_string(&message).unwrap()).unwrap();
        assert_eq!(message, again);
    }

    fn lost(
        from: &serde_json::Value,
        to: &serde_json::Value,
        at: &str,
        out: &mut std::collections::BTreeSet<String>,
    ) {
        use serde_json::Value::*;
        match (from, to) {
            (Object(a), Object(b)) => {
                for (key, value) in a {
                    match b.get(key) {
                        Some(other) => lost(value, other, &format!("{at}.{key}"), out),
                        None => {
                            out.insert(format!("{at}.{key}"));
                        }
                    }
                }
            }
            (Array(a), Array(b)) => a
                .iter()
                .zip(b)
                .for_each(|(a, b)| lost(a, b, &format!("{at}[]"), out)),
            (Number(a), Number(b)) if a.as_f64() == b.as_f64() => {}
            (a, b) if a == b => {}
            (a, b) => {
                out.insert(format!("{at}: {a} -> {b}"));
            }
        }
    }
    /// `start.json`: what a seeded server sent to a window that opened.
    #[test]
    fn no_key_is_missed() {
        let all: serde_json::Value =
            serde_json::from_str(include_str!("../../fixtures/start.json")).unwrap();
        let mut out = std::collections::BTreeSet::new();
        macro_rules! check {
            ($ty:ty, $value:expr, $name:expr) => {{
                let v: &serde_json::Value = &$value;
                let x: $ty = serde_json::from_value(serde_json::Value::clone(v)).expect($name);
                lost(v, &serde_json::to_value(&x).unwrap(), $name, &mut out);
            }};
        }
        for m in all["messages"].as_array().unwrap() {
            check!(Message, *m, "message");
        }
        for e in all["events"].as_array().unwrap() {
            let d = &e["d"];
            match e["t"].as_str().unwrap() {
                "READY" => {
                    check!(User, d["user"], "user");
                    check!(Vec<GuildReady>, d["guilds"], "guilds");
                    check!(Vec<Channel>, d["private_channels"], "dms");
                    check!(Vec<ReadState>, d["read_states"], "read");
                    check!(Vec<UserGuildSettings>, d["user_guild_settings"], "ugs");
                    check!(UserSettings, d["user_settings"], "settings");
                    check!(Vec<Relationship>, d["relationships"], "rel");
                    check!(Vec<Presence>, d["presences"], "presence");
                    check!(Vec<User>, d["users"], "users");
                }
                "MESSAGE_UPDATE" => check!(Message, *d, "message"),
                "USER_SETTINGS_UPDATE" => check!(UserSettings, *d, "settings"),
                _ => {}
            }
        }
        // Premium and gifts, which Relay does not have.
        out.retain(|key| {
            !["premium", "purchase", "gift", "phone"]
                .iter()
                .any(|left_out| key.contains(left_out))
        });
        assert!(
            out.is_empty(),
            "keys of the server that no struct names, or read wrongly: {out:#?}"
        );
    }
}
