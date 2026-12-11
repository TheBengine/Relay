//! What a community can do, decided in one place.
//!
//! Relay has two kinds of community: encrypted (the default, `Protected`) and
//! Open (the host can read messages; webhooks, link previews and
//! community-wide search are possible there and opt-in). Nothing else in the
//! bridge or the UI re-derives this.
use relay_protocol::{chat_features, Bootstrap, ProtectionLevel};

/// Guild feature strings the client can test with `guild.features.has(..)`.
pub const FEATURE_ENCRYPTED: &str = "RELAY_ENCRYPTED";
pub const FEATURE_OPEN: &str = "RELAY_OPEN";
pub const FEATURE_WEBHOOKS: &str = "RELAY_WEBHOOKS";
pub const FEATURE_LINK_PREVIEWS: &str = "RELAY_LINK_PREVIEWS";
pub const FEATURE_COMMUNITY_SEARCH: &str = "RELAY_COMMUNITY_SEARCH";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    /// End-to-end encrypted: the host cannot read messages.
    pub encrypted: bool,
    pub webhooks: bool,
    pub link_previews: bool,
    pub community_search: bool,
}

impl Capabilities {
    pub fn of(bootstrap: &Bootstrap) -> Self {
        let open = bootstrap.protection.level == ProtectionLevel::Open;
        let features = &bootstrap.chat_features;
        let offered = |name: &str| bootstrap.capabilities.iter().any(|c| c == name);
        Self {
            encrypted: !open,
            webhooks: open && features.available && offered(chat_features::WEBHOOKS_CAPABILITY),
            link_previews: open && features.link_previews(),
            community_search: open && features.community_search(),
        }
    }

    /// The `features` list of the guild. Exactly one of the two kind badges.
    pub fn features(&self) -> Vec<&'static str> {
        let mut list = vec![if self.encrypted {
            FEATURE_ENCRYPTED
        } else {
            FEATURE_OPEN
        }];
        if self.webhooks {
            list.push(FEATURE_WEBHOOKS);
        }
        if self.link_previews {
            list.push(FEATURE_LINK_PREVIEWS);
        }
        if self.community_search {
            list.push(FEATURE_COMMUNITY_SEARCH);
        }
        list
    }
}
