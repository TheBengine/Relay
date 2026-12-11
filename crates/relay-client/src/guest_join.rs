//! Joining with only a name, and opening the channel an invitation names.
//! UI-free, so the egui window and the new web UI share it.
use relay_protocol::Channel;

/// Remembered when a join starts from an invitation that names a channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landing {
    pub server_id: String,
    pub channel: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Landed {
    /// Open this text channel.
    Text(String),
    /// Show this voice channel and offer "Join call". Never join by itself.
    Voice(String),
    /// Another server, or a channel this person cannot see: do nothing.
    Nowhere,
}

/// Where the first bootstrap of `server_id` should land, if anywhere.
pub fn land(landing: &Landing, server_id: &str, channels: &[Channel]) -> Landed {
    if landing.server_id != server_id {
        return Landed::Nowhere;
    }
    match channels.iter().find(|channel| channel.id == landing.channel) {
        Some(channel) if channel.kind == "voice" => Landed::Voice(channel.id.clone()),
        Some(channel) => Landed::Text(channel.id.clone()),
        None => Landed::Nowhere,
    }
}

/// The server's rule for a guest's name: trimmed, 2 to 32 characters, nothing
/// invisible or direction-changing.
pub fn valid_name(input: &str) -> Result<String, &'static str> {
    let name = input.trim();
    let length = name.chars().count();
    if !(2..=32).contains(&length)
        || name.chars().any(|c| {
            c.is_control()
                || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200b}'..='\u{200f}' | '\u{feff}')
        })
    {
        return Err("Use a name of 2 to 32 characters.");
    }
    Ok(name.to_owned())
}

/// Whether Relay opens without asking for a Relay account: this PC keeps a
/// guest place on some server, and that place must stay reachable.
pub fn opens_without_account(communities: &[crate::community::SavedCommunity]) -> bool {
    communities.iter().any(|saved| saved.guest)
}

/// What the join form knows when it decides between "only a name" and an account.
#[derive(Clone, Copy, Debug)]
pub struct Form {
    /// The server check said `guest_join`.
    pub offered: bool,
    /// Signed in to a Relay account: that account joins instead.
    pub relay_account: bool,
    /// The owner making the first account of a new server.
    pub creating_server: bool,
    /// The person chose "Use an account instead".
    pub use_account: bool,
}

impl Form {
    pub fn only_a_name(self) -> bool {
        self.offered && !self.relay_account && !self.creating_server && !self.use_account
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(id: &str, kind: &str) -> Channel {
        serde_json::from_value(serde_json::json!({
            "id": id, "name": id, "kind": kind, "topic": ""
        }))
        .unwrap()
    }

    fn landing() -> Landing {
        Landing { server_id: "server-a".into(), channel: "talk".into() }
    }

    #[test]
    fn landing_picks_the_named_channel_only_on_its_own_server() {
        let channels = [channel("general", "text"), channel("talk", "voice"), channel("news", "text")];
        assert_eq!(land(&landing(), "server-a", &channels), Landed::Voice("talk".into()));
        let text = Landing { channel: "news".into(), ..landing() };
        assert_eq!(land(&text, "server-a", &channels), Landed::Text("news".into()));
        assert_eq!(land(&landing(), "server-b", &channels), Landed::Nowhere);
    }

    #[test]
    fn a_missing_channel_lands_nowhere() {
        assert_eq!(land(&landing(), "server-a", &[channel("general", "text")]), Landed::Nowhere);
        assert_eq!(land(&landing(), "server-a", &[]), Landed::Nowhere);
    }

    #[test]
    fn older_servers_offer_no_guest_join() {
        let base = serde_json::json!({"ok":true,"server_name":"S","server_id":"4be44aef-8c98-4db6-a9d5-81c2eb311330",
            "protocol_version":relay_protocol::API_PROTOCOL_VERSION,"rtc_enabled":false});
        let old: crate::connection_setup::ServerSummary = serde_json::from_value(base.clone()).unwrap();
        assert!(!old.guest_join);
        let mut new = base;
        new["guest_join"] = true.into();
        let new: crate::connection_setup::ServerSummary = serde_json::from_value(new).unwrap();
        assert!(new.guest_join);
    }

    #[test]
    fn a_kept_guest_place_opens_relay_without_an_account() {
        use crate::community::SavedCommunity;
        let member = SavedCommunity { url: "https://a.invalid".into(), ..Default::default() };
        assert!(!opens_without_account(&[]));
        assert!(!opens_without_account(&[member.clone()]));
        let guest = SavedCommunity { url: "https://b.invalid".into(), guest: true, ..Default::default() };
        assert!(opens_without_account(&[member, guest]));
    }

    #[test]
    fn the_guest_mark_is_saved_only_when_set() {
        use crate::community::SavedCommunity;
        let plain = serde_json::to_value(SavedCommunity::default()).unwrap();
        assert!(plain.get("guest").is_none());
        let old: SavedCommunity = serde_json::from_value(plain).unwrap();
        assert!(!old.guest);
        let guest = SavedCommunity { guest: true, ..Default::default() };
        assert_eq!(serde_json::to_value(guest).unwrap()["guest"], true);
    }

    #[test]
    fn the_name_form_shows_only_where_it_can_work() {
        let new = Form { offered: true, relay_account: false, creating_server: false, use_account: false };
        assert!(new.only_a_name());
        assert!(!Form { offered: false, ..new }.only_a_name(), "server says no or is older");
        assert!(!Form { relay_account: true, ..new }.only_a_name(), "signed in to Relay");
        assert!(!Form { creating_server: true, ..new }.only_a_name(), "the owner's own first account");
        assert!(!Form { use_account: true, ..new }.only_a_name(), "chose an account instead");
    }

    #[test]
    fn names_follow_the_server_rule() {
        assert_eq!(valid_name("  Søren K ").unwrap(), "Søren K");
        assert_eq!(valid_name("🎮🎮").unwrap(), "🎮🎮");
        for bad in ["", "a", " b ", "new\nline", "evil\u{202e}name", "zero\u{200b}width"] {
            assert!(valid_name(bad).is_err(), "{bad:?}");
        }
        assert!(valid_name(&"x".repeat(32)).is_ok());
        assert!(valid_name(&"x".repeat(33)).is_err());
    }
}
