//! Live call announcements in Discord. Only public policy crosses the wire;
//! the webhook URL and the bot token never enter these types.
use crate::discord::snowflake;
use serde::{Deserialize, Serialize};

pub const INVITATION_PAGE: &str = "https://thebengine.github.io/Relay/";
pub const CAPABILITY: &str = "discord-live-v1";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveCarrier {
    #[default]
    Off,
    Bot,
    Webhook,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveLanguage {
    #[default]
    En,
    Da,
}

/// Unknown fields are ignored on purpose: a newer server may add settings
/// without breaking the settings page of an older app.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiscordLiveSettings {
    pub carrier: LiveCarrier,
    pub room_id: Option<String>,
    pub label: String,
    pub join_text: String,
    pub language: LiveLanguage,
    pub link_enabled: bool,
    pub link_server: String,
    pub voice_status_channel_id: Option<String>,
}

impl DiscordLiveSettings {
    pub fn valid(&self) -> bool {
        let line =
            |v: &str, max: usize| v.chars().count() <= max && !v.chars().any(char::is_control);
        let on = self.carrier != LiveCarrier::Off;
        self.room_id
            .as_ref()
            .is_none_or(|r| !r.is_empty() && line(r, 128))
            && line(&self.label, 80)
            && self.join_text.chars().count() <= 700
            && !self.join_text.chars().any(|c| c.is_control() && c != '\n')
            && line(&self.link_server, 200)
            && self
                .voice_status_channel_id
                .as_deref()
                .is_none_or(|c| snowflake(c).is_some())
            && (!on || (self.room_id.is_some() && !self.label.trim().is_empty()))
            && (!self.link_enabled || public_address(&self.link_server))
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DiscordLiveView {
    pub settings: DiscordLiveSettings,
    pub status: String,
    pub voice_status: String,
    pub webhook_saved: bool,
    pub bot_ready: bool,
    pub preview: Option<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct WebhookUrl {
    pub id: u64,
    pub token: String,
}

// A webhook token is a credential: keep it out of logs and panics.
impl std::fmt::Debug for WebhookUrl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WebhookUrl")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// Accepts only the URL Discord's "Copy Webhook URL" produces. The server
/// later sends requests to it, so nothing else may ever pass.
pub fn webhook_url(input: &str) -> Option<WebhookUrl> {
    let input = input.trim();
    if input.len() > 400 || input.contains(['?', '#']) {
        return None;
    }
    let url = url::Url::parse(input).ok()?;
    if url.scheme() != "https"
        || !matches!(
            url.host_str(),
            Some("discord.com" | "discordapp.com" | "canary.discord.com" | "ptb.discord.com")
        )
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let parts: Vec<&str> = url.path().split('/').collect();
    let (id, token) = match parts.as_slice() {
        ["", "api", "webhooks", id, token] => (id, token),
        ["", "api", version, "webhooks", id, token]
            if version.len() <= 4
                && version.starts_with('v')
                && version[1..].bytes().all(|b| b.is_ascii_digit())
                && version.len() > 1 =>
        {
            (id, token)
        }
        _ => return None,
    };
    let id = snowflake(id)?;
    (!token.is_empty()
        && token.len() <= 200
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
    .then(|| WebhookUrl {
        id,
        token: (*token).to_owned(),
    })
}

/// Whether a server address may be published in a link: a web address that a
/// stranger's computer can reach, never this PC, a home network or Tailscale.
pub fn public_address(input: &str) -> bool {
    if input.len() > 200 || input.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    let Ok(url) = url::Url::parse(input) else {
        return false;
    };
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !matches!(url.path(), "" | "/")
    {
        return false;
    }
    match url.host() {
        Some(url::Host::Domain(name)) => {
            let name = name.trim_end_matches('.').to_ascii_lowercase();
            name.contains('.')
                && name != "localhost"
                && ![".localhost", ".local", ".internal", ".lan", ".home.arpa"]
                    .iter()
                    .any(|end| name.ends_with(end))
        }
        Some(url::Host::Ipv4(ip)) => {
            let [a, b, ..] = ip.octets();
            !(ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || ip.is_multicast()
                || (a == 100 && (64..128).contains(&b)))
        }
        Some(url::Host::Ipv6(ip)) => {
            let first = ip.segments()[0];
            !(ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || first & 0xfe00 == 0xfc00
                || first & 0xffc0 == 0xfe80
                || ip.to_ipv4_mapped().is_some())
        }
        None => false,
    }
}

/// A plain version 1 invitation on the invitation page. It carries no device
/// verification, no private-network share and no long-lived token.
pub fn live_link(server: &str, server_id: &str, code: &str) -> String {
    let fields = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("v", "1")
        .append_pair("server", server)
        .append_pair("server_id", server_id)
        .append_pair("invite", code)
        .finish();
    format!("{INVITATION_PAGE}#{fields}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0f0e0d0c-0b0a-4908-8706-050403020100";

    fn live() -> DiscordLiveSettings {
        DiscordLiveSettings {
            carrier: LiveCarrier::Webhook,
            room_id: Some("room-1".into()),
            label: "Friday games".into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_copied_discord_webhook_url_is_accepted() {
        let url =
            webhook_url("https://discord.com/api/webhooks/123456789012345678/AbC-_dEf").unwrap();
        assert_eq!(url.id, 123456789012345678);
        assert_eq!(url.token, "AbC-_dEf");
        for other in [
            " https://discord.com/api/webhooks/1/t \n",
            "https://discordapp.com/api/webhooks/1/t",
            "https://canary.discord.com/api/webhooks/1/t",
            "https://ptb.discord.com/api/webhooks/1/t",
            "https://discord.com/api/v10/webhooks/1/t",
        ] {
            assert_eq!(
                webhook_url(other).map(|u| (u.id, u.token)),
                Some((1, "t".into())),
                "{other}"
            );
        }
    }

    #[test]
    fn anything_that_is_not_exactly_a_discord_webhook_is_refused() {
        let long = format!("https://discord.com/api/webhooks/1/{}", "a".repeat(201));
        for bad in [
            "",
            "http://discord.com/api/webhooks/1/t",
            "https://example.org/api/webhooks/1/t",
            "https://discord.com.example.org/api/webhooks/1/t",
            "https://user@discord.com/api/webhooks/1/t",
            "https://discord.com:8443/api/webhooks/1/t",
            "https://discord.com/api/webhooks/1/t?wait=true",
            "https://discord.com/api/webhooks/1/t#x",
            "https://discord.com/api/webhooks/1/t/slack",
            "https://discord.com/api/webhooks/1",
            "https://discord.com/api/webhooks/abc/t",
            "https://discord.com/api/webhooks/0/t",
            "https://discord.com/api/webhooks/1/t%2Fx",
            "https://discord.com/api/webhooks/1/t.x",
            "https://discord.com/api/v10/x/webhooks/1/t",
            long.as_str(),
        ] {
            assert!(webhook_url(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn the_token_is_not_printed_by_debug() {
        let url = webhook_url("https://discord.com/api/webhooks/1/SecretTokenValue").unwrap();
        assert!(!format!("{url:?}").contains("SecretTokenValue"));
    }

    #[test]
    fn only_addresses_reachable_from_the_internet_are_public() {
        for good in [
            "https://relay.example.org",
            "http://203.0.113.5:4580",
            "https://relay.example.org:4580/",
        ] {
            assert!(public_address(good), "{good}");
        }
        let long = format!("https://{}.example.org", "a".repeat(200));
        for bad in [
            "",
            "http://localhost:4580",
            "http://sub.localhost:4580",
            "http://127.0.0.1:4580",
            "http://192.168.1.5:4580",
            "http://10.0.0.1",
            "http://172.16.4.4",
            "http://100.85.18.105:4580",
            "http://169.254.1.1",
            "http://0.0.0.0:4580",
            "http://[::1]:4580",
            "http://[fd00::1]",
            "http://[fe80::1]",
            "http://myserver:4580",
            "http://printer.local:4580",
            "ftp://x.org",
            "https://user@relay.example.org",
            "https://relay.example.org/?a=1",
            "https://relay.example.org/#a",
            "https://relay.example.org/path",
            "relay.example.org",
            long.as_str(),
        ] {
            assert!(!public_address(bad), "{bad}");
        }
    }

    #[test]
    fn the_link_is_a_plain_version_one_invitation_on_the_invitation_page() {
        assert_eq!(
            live_link("https://relay.example.org", ID, "code_-"),
            format!("https://thebengine.github.io/Relay/#v=1&server=https%3A%2F%2Frelay.example.org&server_id={ID}&invite=code_-")
        );
        let longest = format!("https://{}.org", "a".repeat(188));
        assert_eq!(longest.len(), 200);
        // A Discord link button takes at most 512 characters.
        assert!(live_link(&longest, ID, &"c".repeat(43)).len() <= 512);
    }

    #[test]
    fn default_settings_are_valid_and_off() {
        let s = DiscordLiveSettings::default();
        assert!(s.valid());
        assert_eq!(s.carrier, LiveCarrier::Off);
    }

    #[test]
    fn a_chosen_carrier_needs_a_room_and_a_label() {
        assert!(live().valid());
        assert!(!DiscordLiveSettings {
            room_id: None,
            ..live()
        }
        .valid());
        assert!(!DiscordLiveSettings {
            room_id: Some(String::new()),
            ..live()
        }
        .valid());
        assert!(!DiscordLiveSettings {
            label: "  ".into(),
            ..live()
        }
        .valid());
    }

    #[test]
    fn text_limits_hold_even_when_off() {
        let off = DiscordLiveSettings::default;
        assert!(DiscordLiveSettings {
            label: "a".repeat(80),
            ..off()
        }
        .valid());
        assert!(!DiscordLiveSettings {
            label: "a".repeat(81),
            ..off()
        }
        .valid());
        assert!(DiscordLiveSettings {
            join_text: "a\nb".repeat(233),
            ..off()
        }
        .valid());
        assert!(!DiscordLiveSettings {
            join_text: "a".repeat(701),
            ..off()
        }
        .valid());
        assert!(!DiscordLiveSettings {
            label: "a\nb".into(),
            ..off()
        }
        .valid());
        assert!(!DiscordLiveSettings {
            join_text: "a\u{7}b".into(),
            ..off()
        }
        .valid());
        assert!(!DiscordLiveSettings {
            room_id: Some("r".repeat(129)),
            ..off()
        }
        .valid());
        assert!(!DiscordLiveSettings {
            link_server: "a".repeat(201),
            ..off()
        }
        .valid());
    }

    #[test]
    fn the_link_switch_needs_a_public_address() {
        assert!(DiscordLiveSettings {
            link_enabled: true,
            link_server: "https://relay.example.org".into(),
            ..live()
        }
        .valid());
        assert!(!DiscordLiveSettings {
            link_enabled: true,
            ..live()
        }
        .valid());
        assert!(!DiscordLiveSettings {
            link_enabled: true,
            link_server: "http://192.168.1.5:4580".into(),
            ..live()
        }
        .valid());
        // A stale private address is harmless while the switch is off.
        assert!(DiscordLiveSettings {
            link_server: "http://192.168.1.5:4580".into(),
            ..live()
        }
        .valid());
    }

    #[test]
    fn the_voice_status_channel_is_a_discord_id() {
        assert!(DiscordLiveSettings {
            voice_status_channel_id: Some("123456789012345678".into()),
            ..live()
        }
        .valid());
        assert!(!DiscordLiveSettings {
            voice_status_channel_id: Some("general".into()),
            ..live()
        }
        .valid());
        assert!(!DiscordLiveSettings {
            voice_status_channel_id: Some(String::new()),
            ..live()
        }
        .valid());
    }

    #[test]
    fn unknown_fields_from_a_newer_server_do_not_break_parsing() {
        let s: DiscordLiveSettings =
            serde_json::from_str(r#"{"carrier":"bot","language":"da","future":true}"#).unwrap();
        assert_eq!(
            (s.carrier, s.language),
            (LiveCarrier::Bot, LiveLanguage::Da)
        );
        let v: DiscordLiveView = serde_json::from_str(r#"{"status":"live","later":1}"#).unwrap();
        assert_eq!(v.status, "live");
    }
}
