//! Optional host-side chat features for open communities: link previews,
//! community-wide search and incoming webhooks. None of them can read a
//! protected community's messages, so the host refuses them there.
use serde::{Deserialize, Serialize};

pub const LINK_PREVIEWS_CAPABILITY: &str = "link-previews-v1";
pub const COMMUNITY_SEARCH_CAPABILITY: &str = "community-search-v1";
pub const WEBHOOKS_CAPABILITY: &str = "webhooks-v1";
pub const JOIN_SOUNDS_CAPABILITY: &str = "join-sounds-v1";

/// The owner's choices. Both are off until an administrator turns them on.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct ChatFeatureSettings {
    /// The host fetches a page's title, description and picture when a member
    /// asks for a preview, so members' own addresses are never sent to the site.
    pub link_previews: bool,
    /// Members can search every channel they can read at once. Uses the
    /// SQLite full-text index the host already keeps for open communities.
    pub community_search: bool,
}

/// What the client should offer: the settings, and whether they apply now
/// (only open communities, never the Friends service).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct ChatFeatures {
    pub settings: ChatFeatureSettings,
    /// False while the community is protected; the settings are then kept but unused.
    pub available: bool,
}
impl ChatFeatures {
    pub fn link_previews(&self) -> bool {
        self.available && self.settings.link_previews
    }
    pub fn community_search(&self) -> bool {
        self.available && self.settings.community_search
    }
}

/// A host-made preview. `image_url` is a path on the host, never the site's own address.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct LinkPreview {
    pub url: String,
    pub site_name: String,
    pub title: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_height: Option<u32>,
}

/// Longest URL the host will preview.
pub const MAX_PREVIEW_URL: usize = 2048;

/// One page of community-wide search results, newest first.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SearchPage {
    pub messages: Vec<crate::Message>,
    /// Pass as `before` to get older results.
    pub next_before: Option<u64>,
}

/// An incoming webhook as administrators see it. The secret is shown only once.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Webhook {
    pub id: String,
    pub channel_id: String,
    pub name: String,
    /// The account the webhook's messages are shown under.
    pub user_id: String,
    pub created_by: String,
    pub created_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CreateWebhook {
    pub channel_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct EditWebhook {
    pub name: Option<String>,
    pub channel_id: Option<String>,
}

/// Returned when a webhook is made or its secret is replaced.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WebhookSecret {
    pub webhook: Webhook,
    /// The secret part of the address. Store it like a password.
    pub token: String,
    /// Host-relative address to post to, for example `/api/hooks/<id>/<token>`.
    /// Add `/github` or `/slack` for those formats.
    pub path: String,
}

/// The webhook role shown on messages posted by a webhook.
pub const WEBHOOK_ROLE: &str = "webhook";
pub const MAX_WEBHOOK_NAME_CHARS: usize = 80;
pub const MAX_WEBHOOKS: usize = 50;

pub fn valid_webhook_name(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty()
        && trimmed.chars().count() <= MAX_WEBHOOK_NAME_CHARS
        && !trimmed.chars().any(|c| {
            c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
}
