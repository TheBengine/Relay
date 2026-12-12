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
            // The server's rule: no character that is drawn as nothing, except
            // an emoji's presentation selector.
            c.is_control()
                || matches!(c,
                    '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}'..='\u{1160}' | '\u{17b4}'..='\u{17b5}'
                    | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
                    | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{feff}' | '\u{ffa0}'
                    | '\u{fff0}'..='\u{fff8}' | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}'
                    | '\u{e0000}'..='\u{e0fff}')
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

/// What the app knows at start about how saved logins come back.
#[derive(Clone, Copy, Debug)]
pub struct StartFacts {
    /// This copy has the Relay account service.
    pub account_service: bool,
    /// A Relay account is remembered; restoring it reopens servers itself.
    pub relay_identity_saved: bool,
    /// "Keep me signed in".
    pub remember: bool,
}

/// The saved login to reopen at start, as (address, expected server id).
/// A guest place always comes back: it has no password to sign in with.
pub fn resume_at_start(
    facts: StartFacts,
    last_url: &str,
    communities: &[crate::community::SavedCommunity],
) -> Option<(String, Option<String>)> {
    let found = if !facts.account_service {
        communities.iter().find(|saved| facts.remember && saved.url == last_url)
    } else if !facts.relay_identity_saved {
        communities
            .iter()
            .filter(|saved| saved.guest)
            .max_by_key(|saved| saved.url == last_url)
    } else {
        None
    }?;
    Some((found.url.clone(), Some(found.server_id.clone()).filter(|id| !id.is_empty())))
}

/// A refused join that means "use an account here": the owner switched
/// guests off after the server check said they were welcome.
pub fn refusal_wants_account(error: &str) -> bool {
    error == relay_protocol::GUESTS_OFF_MESSAGE
}

/// The saved logins a Relay account owns: guest places are left out, so
/// signing out of Relay or changing "Stay signed in" never touches them.
pub fn without_guest_places(
    mut urls: Vec<String>,
    communities: &[crate::community::SavedCommunity],
) -> Vec<String> {
    urls.retain(|url| !communities.iter().any(|saved| saved.guest && saved.url == *url));
    urls
}

/// The second line of "Remove saved server?".
pub fn removal_text(guest: bool) -> &'static str {
    if guest {
        "You joined as a guest. Removing it signs you out, and your place and your messages on this PC are gone. To keep them, choose Keep your place under Server settings > Overview first."
    } else {
        "This signs you out here and removes the saved connection. Your server, account, messages and encryption keys are kept. You can add the server again later."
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
    fn the_start_reopens_a_kept_guest_place() {
        use crate::community::SavedCommunity;
        let a = SavedCommunity { url: "https://a.invalid".into(), server_id: "id-a".into(), ..Default::default() };
        let g = SavedCommunity { url: "https://g.invalid".into(), server_id: "id-g".into(), guest: true, ..Default::default() };
        let saved = [a.clone(), g.clone()];
        let open = |service, identity, remember, last: &str| {
            resume_at_start(StartFacts { account_service: service, relay_identity_saved: identity, remember }, last, &saved)
        };
        // Without the account service: the last server, if logins are remembered.
        assert_eq!(open(false, false, true, &a.url), Some((a.url.clone(), Some("id-a".into()))));
        assert_eq!(open(false, false, false, &a.url), None);
        // With it and no Relay account to restore: the guest place, always.
        assert_eq!(open(true, false, false, &a.url), Some((g.url.clone(), Some("id-g".into()))));
        assert_eq!(open(true, false, true, &g.url), Some((g.url.clone(), Some("id-g".into()))));
        // A Relay account being restored reopens servers itself.
        assert_eq!(open(true, true, true, &g.url), None);
        assert_eq!(resume_at_start(StartFacts { account_service: true, relay_identity_saved: false, remember: true }, &a.url, &[a.clone()]), None);
    }

    #[test]
    fn a_server_that_switched_guests_off_sends_people_to_the_account_form() {
        assert!(refusal_wants_account("This server requires an account."));
        assert!(!refusal_wants_account("That name is already in use here. Choose another."));
    }

    #[test]
    fn signing_out_of_relay_leaves_guest_places_alone() {
        use crate::community::SavedCommunity;
        let saved = [
            SavedCommunity { url: "https://a.invalid".into(), ..Default::default() },
            SavedCommunity { url: "https://g.invalid".into(), guest: true, ..Default::default() },
        ];
        let urls = vec!["https://a.invalid".to_owned(), "https://g.invalid".to_owned(), "https://people.invalid".to_owned()];
        assert_eq!(without_guest_places(urls, &saved), ["https://a.invalid", "https://people.invalid"]);
    }

    #[test]
    fn removing_a_guest_place_says_what_is_lost() {
        assert!(removal_text(false).contains("are kept"));
        let guest = removal_text(true);
        assert!(guest.contains("as a guest") && guest.contains("gone") && !guest.contains("are kept"));
    }

    #[test]
    fn names_follow_the_server_rule() {
        assert_eq!(valid_name("  Søren K ").unwrap(), "Søren K");
        assert_eq!(valid_name("🎮🎮").unwrap(), "🎮🎮");
        assert!(valid_name("Heart \u{2764}\u{fe0f}").is_ok());
        for bad in ["", "a", " b ", "new\nline", "evil\u{202e}name", "zero\u{200b}width", "word\u{2060}joiner", "soft\u{ad}hyphen"] {
            assert!(valid_name(bad).is_err(), "{bad:?}");
        }
        assert!(valid_name(&"x".repeat(32)).is_ok());
        assert!(valid_name(&"x".repeat(33)).is_err());
    }
}
