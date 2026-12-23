// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/RuntimeConfigSnapshot.ts, packages/instance_bootstrap/src/{ClientRuntimeDiscovery,Discovery}.ts

//! What the server says of itself in `/.well-known/fluxer`. Single sign-on, the age rules of countries
//! and the move of Fluxer's own domains are not read.

use super::network_origin::{absolute_http_url, normalize_instance_endpoint, InstanceEndpointKind};
use base::constants::account_config_constants::{
    email_delivery_states, guild_join_gates, instant_account_availability, interaction_tier_modes, verification_bases,
};
use base::constants::account_identity_constants::{account_identity_modes, tag_styles};
use base::constants::badge_constants::BUILT_IN_GUILD_BADGE_KINDS;
use base::constants::limit_config_metadata::LIMIT_KEYS;
use base::{Id, Str};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Of another kind than expected counts as not there.
fn lenient<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(from: D) -> Result<T, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(from)?).unwrap_or_default())
}
fn yes_unless_false<'de, D: Deserializer<'de>>(from: D) -> Result<bool, D::Error> {
    Ok(Value::deserialize(from)?.as_bool().unwrap_or(true))
}
fn yes() -> bool {
    true
}
fn text<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Str>, D::Error> {
    Ok(lenient::<D, Option<Str>>(from)?.filter(|text| !text.trim().is_empty()))
}
fn url<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Str>, D::Error> {
    Ok(lenient::<D, Option<Str>>(from)?.and_then(|text| absolute_http_url(&text)))
}
fn hex_color<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Str>, D::Error> {
    Ok(lenient::<D, Option<Str>>(from)?.and_then(|text| normalize_hex_color(&text)))
}
fn theme_color<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Str>, D::Error> {
    Ok(lenient::<D, Option<Str>>(from)?.and_then(|text| normalize_theme_color(&text)))
}

/// `#abc` and `aabbcc` become `#aabbcc`.
pub fn normalize_hex_color(value: &str) -> Option<Str> {
    let value = value.trim();
    let digits = value.strip_prefix('#').unwrap_or(value).to_ascii_lowercase();
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    match digits.len() {
        3 => Some(digits.chars().fold("#".to_string(), |all, digit| format!("{all}{digit}{digit}")).into()),
        6 => Some(format!("#{digits}").into()),
        _ => None,
    }
}

/// Black stands for "none chosen".
pub fn normalize_theme_color(value: &str) -> Option<Str> {
    normalize_hex_color(value).filter(|color| *color != "#000000")
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct InstanceFeatures {
    pub voice_enabled: bool,
    pub stripe_enabled: bool,
    pub self_hosted: bool,
    pub presigned_attachment_uploads: bool,
    pub emails_enabled: bool,
    #[serde(default, deserialize_with = "lenient")]
    pub premium_enabled: bool,
    #[serde(default, deserialize_with = "lenient")]
    pub stripe_serviceable: bool,
    #[serde(default, deserialize_with = "lenient")]
    pub desktop_modules_enabled: Option<bool>,
    #[serde(default, deserialize_with = "lenient")]
    pub identifier_first: Option<bool>,
    #[serde(default, deserialize_with = "lenient")]
    pub instant_accounts: Option<bool>,
    #[serde(default, deserialize_with = "lenient")]
    pub email_codes: Option<bool>,
    #[serde(default, deserialize_with = "lenient")]
    pub date_of_birth_step: Option<bool>,
    #[serde(default, deserialize_with = "lenient")]
    pub discovery_enabled: Option<bool>,
    #[serde(default, deserialize_with = "lenient")]
    pub proxy_attachments_through_api: Option<bool>,
    #[serde(default, deserialize_with = "lenient")]
    pub account_deletion_grace_period_hours: Option<u32>,
    #[serde(default, deserialize_with = "lenient")]
    pub account_identity: Option<Str>,
    #[serde(default, deserialize_with = "lenient")]
    pub tag_style: Option<Str>,
    #[serde(default, deserialize_with = "lenient")]
    pub instant_account_availability: Option<Str>,
    #[serde(default, deserialize_with = "lenient")]
    pub interaction_tier: Option<Str>,
    #[serde(default, deserialize_with = "lenient")]
    pub guild_join_gate: Option<Str>,
    #[serde(default, deserialize_with = "lenient")]
    pub email_delivery_state: Option<Str>,
    #[serde(default, deserialize_with = "lenient")]
    pub verification_basis: Option<Str>,
}

/// As a Relay server without any extras describes itself: what is read before its answer is there.
impl Default for InstanceFeatures {
    fn default() -> Self {
        Self {
            voice_enabled: false,
            stripe_enabled: false,
            self_hosted: true,
            presigned_attachment_uploads: true,
            emails_enabled: false,
            premium_enabled: false,
            stripe_serviceable: false,
            desktop_modules_enabled: Some(false),
            identifier_first: Some(false),
            instant_accounts: Some(false),
            email_codes: Some(false),
            date_of_birth_step: Some(false),
            discovery_enabled: Some(false),
            proxy_attachments_through_api: Some(false),
            account_deletion_grace_period_hours: None,
            account_identity: Some(Str::Static(account_identity_modes::USERNAME)),
            tag_style: Some(Str::Static(tag_styles::NONE)),
            instant_account_availability: Some(Str::Static(instant_account_availability::REGISTRATION_CLOSED)),
            interaction_tier: None,
            guild_join_gate: None,
            email_delivery_state: Some(Str::Static(email_delivery_states::OFF_USERNAME_MODE)),
            verification_basis: Some(Str::Static(verification_bases::LOCAL_CREDENTIAL)),
        }
    }
}

impl InstanceFeatures {
    fn keep_known(mut self) -> Self {
        let keep = |value: &mut Option<Str>, known: &[(&str, &str)]| {
            if value.as_ref().is_some_and(|value| !known.iter().any(|(_, known)| value == known)) {
                *value = None;
            }
        };
        keep(&mut self.account_identity, account_identity_modes::ENTRIES);
        keep(&mut self.tag_style, tag_styles::ENTRIES);
        keep(&mut self.instant_account_availability, instant_account_availability::ENTRIES);
        keep(&mut self.interaction_tier, interaction_tier_modes::ENTRIES);
        keep(&mut self.guild_join_gate, guild_join_gates::ENTRIES);
        keep(&mut self.email_delivery_state, email_delivery_states::ENTRIES);
        keep(
            &mut self.verification_basis,
            &[("", verification_bases::CONFIRMED_EMAIL), ("", verification_bases::LOCAL_CREDENTIAL)],
        );
        self
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct InstanceRegistration {
    /// `open`, `approval` or `closed`.
    pub mode: Str,
    pub admin_registration_urls_enabled: bool,
}
impl Default for InstanceRegistration {
    fn default() -> Self {
        Self { mode: "closed".into(), admin_registration_urls_enabled: false }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct InstanceCommunity {
    pub single_community: bool,
    #[serde(default, deserialize_with = "lenient")]
    pub single_community_guild_id: Option<Id>,
    pub direct_messages_disabled: bool,
    /// The same as `direct_messages_disabled` where the server does not say it.
    #[serde(default, deserialize_with = "lenient")]
    pub friends_disabled: bool,
    #[serde(default = "yes", deserialize_with = "yes_unless_false")]
    pub personal_notes_enabled: bool,
    #[serde(default = "yes", deserialize_with = "yes_unless_false")]
    pub guild_create_access: bool,
}
impl Default for InstanceCommunity {
    fn default() -> Self {
        Self {
            single_community: false,
            single_community_guild_id: None,
            direct_messages_disabled: false,
            friends_disabled: false,
            personal_notes_enabled: true,
            guild_create_access: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct InstanceConnectionProvider {
    pub id: Str,
    pub name: Str,
    #[serde(default, deserialize_with = "url")]
    pub icon_url: Option<Str>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct InstanceServices {
    pub gif_enabled: bool,
    pub youtube_enabled: bool,
    pub bluesky_enabled: bool,
    #[serde(default, deserialize_with = "lenient")]
    pub connection_providers: Vec<InstanceConnectionProvider>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LimitFilter {
    #[serde(default, deserialize_with = "lenient")]
    pub traits: Vec<Str>,
    #[serde(default, deserialize_with = "lenient")]
    pub guild_features: Vec<Str>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LimitRule {
    pub id: Str,
    pub filters: Option<LimitFilter>,
    pub limits: BTreeMap<Str, f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LimitConfigSnapshot {
    pub version: Option<u32>,
    pub trait_definitions: Vec<Str>,
    pub rules: Vec<LimitRule>,
}

#[derive(Deserialize)]
struct WireLimitRule {
    id: Str,
    filters: Option<LimitFilter>,
    overrides: Option<BTreeMap<Str, f64>>,
    limits: Option<BTreeMap<Str, f64>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireLimits {
    #[serde(default, deserialize_with = "lenient")]
    version: Option<u32>,
    trait_definitions: Vec<Str>,
    rules: Vec<WireLimitRule>,
}

impl WireLimits {
    /// With `expandWireFormat`: rules with `overrides` stand on the defaults of the client.
    fn expand(self) -> Result<LimitConfigSnapshot, Str> {
        let rule = |rule: WireLimitRule| {
            let mut limits = match (rule.overrides, rule.limits) {
                (Some(overrides), _) => {
                    let defaults = super::limit_resolver_adapter::DEFAULT_RESTRICTED_LIMITS;
                    let mut limits: BTreeMap<Str, f64> = defaults.iter().map(|(key, value)| (Str::Static(key), *value)).collect();
                    limits.extend(overrides);
                    limits
                }
                (None, Some(limits)) => limits,
                (None, None) => return Err(Str::Static("limits.rules has a rule without limits")),
            };
            limits.retain(|key, _| LIMIT_KEYS.contains(&key.as_str()));
            Ok(LimitRule { id: rule.id, filters: rule.filters, limits })
        };
        let rules = self.rules.into_iter().map(rule).collect::<Result<_, _>>()?;
        Ok(LimitConfigSnapshot { version: self.version, trait_definitions: self.trait_definitions, rules })
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct InstanceBranding {
    pub product_name: Str,
    #[serde(default, deserialize_with = "url")]
    pub icon_url: Option<Str>,
    #[serde(default, deserialize_with = "url")]
    pub symbol_url: Option<Str>,
    #[serde(default, deserialize_with = "url")]
    pub logo_url: Option<Str>,
    #[serde(default, deserialize_with = "url")]
    pub wordmark_url: Option<Str>,
    #[serde(default, deserialize_with = "url")]
    pub favicon_url: Option<Str>,
    #[serde(default, deserialize_with = "url")]
    pub favicon_dark_url: Option<Str>,
    #[serde(default, deserialize_with = "theme_color")]
    pub theme_color: Option<Str>,
    #[serde(default, deserialize_with = "text")]
    pub status_page_url: Option<Str>,
    #[serde(default, deserialize_with = "lenient")]
    pub status_page_instatus: bool,
    #[serde(default, deserialize_with = "text")]
    pub status_page_incident_history_url: Option<Str>,
    #[serde(default, deserialize_with = "url")]
    pub sign_in_backdrop_url: Option<Str>,
    #[serde(default, deserialize_with = "hex_color")]
    pub premium_page_color: Option<Str>,
    #[serde(default, deserialize_with = "text")]
    pub custom_css: Option<Str>,
    #[serde(default, deserialize_with = "text")]
    pub upload_limit_message: Option<Str>,
    #[serde(default, deserialize_with = "lenient")]
    pub trusted_domains: Vec<Str>,
}
impl Default for InstanceBranding {
    fn default() -> Self {
        Self {
            product_name: Str::EMPTY,
            icon_url: None,
            symbol_url: None,
            logo_url: None,
            wordmark_url: None,
            favicon_url: None,
            favicon_dark_url: None,
            theme_color: None,
            status_page_url: None,
            status_page_instatus: false,
            status_page_incident_history_url: None,
            sign_in_backdrop_url: None,
            premium_page_color: None,
            custom_css: None,
            upload_limit_message: None,
            trusted_domains: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct InstanceSetup {
    pub configured: bool,
    #[serde(default, deserialize_with = "url")]
    pub admin_url: Option<Str>,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct InstanceLegal {
    #[serde(default, deserialize_with = "url")]
    pub terms_url: Option<Str>,
    #[serde(default, deserialize_with = "url")]
    pub privacy_url: Option<Str>,
    #[serde(default, deserialize_with = "url")]
    pub guidelines_url: Option<Str>,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct InstanceAppRegistration {
    pub collect_date_of_birth: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct InstanceAppPublic {
    pub branding: InstanceBranding,
    pub setup: InstanceSetup,
    pub legal: InstanceLegal,
    pub registration: InstanceAppRegistration,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct InstanceNotice {
    pub id: Str,
    pub message: Str,
    #[serde(default, deserialize_with = "url")]
    pub url: Option<Str>,
    #[serde(default, deserialize_with = "lenient")]
    pub starts_at: Option<base::wire::When>,
    #[serde(default, deserialize_with = "lenient")]
    pub ends_at: Option<base::wire::When>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct InstanceGuildBadge {
    pub id: Str,
    pub name: Str,
    #[serde(default, deserialize_with = "text")]
    pub description: Option<Str>,
    pub asset_url: Str,
    #[serde(default, deserialize_with = "url")]
    pub href: Option<Str>,
    #[serde(default, deserialize_with = "text")]
    pub position: Option<Str>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct InstanceBuiltInGuildBadgeImages {
    #[serde(default, deserialize_with = "text")]
    pub verified: Option<Str>,
    #[serde(default, deserialize_with = "text")]
    pub partnered: Option<Str>,
    #[serde(default, deserialize_with = "text")]
    pub discoverable: Option<Str>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RuntimeConfigSnapshot {
    pub api_endpoint: Str,
    pub api_public_endpoint: Str,
    pub gateway_endpoint: Str,
    pub media_endpoint: Str,
    pub static_cdn_endpoint: Str,
    pub marketing_endpoint: Str,
    pub admin_endpoint: Str,
    pub invite_endpoint: Str,
    pub gift_endpoint: Str,
    pub web_app_endpoint: Str,
    pub upload_relay_endpoint: Option<Str>,
    pub gif_provider: Str,
    pub gif_provider_display_name: Str,
    pub gif_attribution_required: bool,
    pub api_code_version: u32,
    pub features: InstanceFeatures,
    pub registration: InstanceRegistration,
    pub community: InstanceCommunity,
    pub services: InstanceServices,
    pub public_push_vapid_key: Option<Str>,
    pub limits: Rc<LimitConfigSnapshot>,
    pub app_public: Rc<InstanceAppPublic>,
    pub notice: Option<InstanceNotice>,
    pub guild_badges: Rc<[InstanceGuildBadge]>,
    pub guild_badges_partial: bool,
    pub custom_badges_version: Option<Str>,
    pub built_in_guild_badge_images: InstanceBuiltInGuildBadgeImages,
    /// Of `BUILT_IN_GUILD_BADGE_KINDS`, in its order.
    pub hidden_built_in_guild_badges: Rc<[Str]>,
}

#[derive(Deserialize)]
struct Endpoints {
    api: Str,
    api_client: Str,
    api_public: Str,
    gateway: Str,
    media: Str,
    #[serde(default, deserialize_with = "lenient")]
    upload_relay: Option<Str>,
    static_cdn: Str,
    marketing: Str,
    admin: Str,
    invite: Str,
    gift: Str,
    webapp: Str,
}

#[derive(Deserialize)]
struct Gif {
    provider: Str,
    display_name: Str,
    attribution_required: bool,
}

#[derive(Default, Deserialize)]
struct Push {
    #[serde(default, deserialize_with = "text")]
    public_vapid_key: Option<Str>,
}

#[derive(Deserialize)]
struct Document {
    api_code_version: u32,
    endpoints: Endpoints,
    features: InstanceFeatures,
    gif: Gif,
    registration: InstanceRegistration,
    community: InstanceCommunity,
    services: InstanceServices,
    limits: WireLimits,
    #[serde(default, deserialize_with = "lenient")]
    push: Push,
    app_public: InstanceAppPublic,
    #[serde(default, deserialize_with = "lenient")]
    notice: Option<InstanceNotice>,
    #[serde(default, deserialize_with = "lenient")]
    guild_badges: Vec<InstanceGuildBadge>,
    #[serde(default, deserialize_with = "lenient")]
    guild_badges_partial: bool,
    #[serde(default, deserialize_with = "text")]
    custom_badges_version: Option<Str>,
    #[serde(default, deserialize_with = "lenient")]
    built_in_guild_badge_images: InstanceBuiltInGuildBadgeImages,
    #[serde(default, deserialize_with = "lenient")]
    hidden_built_in_guild_badges: Vec<Str>,
}

/// Defaults that depend on another key.
fn fill_in(document: &mut Value) {
    let derive = |object: Option<&mut Value>, key: &str, from: &str, turn: bool| {
        let Some(object) = object.and_then(Value::as_object_mut) else { return };
        if !object.get(key).is_some_and(Value::is_boolean) {
            let value = object.get(from).and_then(Value::as_bool).unwrap_or(false) != turn;
            object.insert(key.into(), value.into());
        }
    };
    derive(document.get_mut("features"), "premium_enabled", "self_hosted", true);
    derive(document.get_mut("community"), "friends_disabled", "direct_messages_disabled", false);
}

/// `parseInstanceDiscoveryDocument`, `projectClientRuntimeDiscovery` and `requireRuntimeConfigSnapshot` in one.
/// An error says what the document lacks.
pub fn runtime_snapshot_from_discovery(json: &str) -> Result<RuntimeConfigSnapshot, Str> {
    let mut value: Value = serde_json::from_str(json).map_err(|error| Str::from(error.to_string()))?;
    fill_in(&mut value);
    let document: Document = serde_json::from_value(value).map_err(|error| Str::from(error.to_string()))?;
    let endpoint = |name: &str, value: &Str, kind| {
        normalize_instance_endpoint(value, kind).ok_or_else(|| Str::from(format!("endpoints.{name} is not an absolute endpoint")))
    };
    let from = &document.endpoints;
    let service = InstanceEndpointKind::Service;
    endpoint("api", &from.api, service)?;
    Ok(RuntimeConfigSnapshot {
        api_endpoint: endpoint("api_client", &from.api_client, service)?,
        api_public_endpoint: endpoint("api_public", &from.api_public, service)?,
        gateway_endpoint: endpoint("gateway", &from.gateway, InstanceEndpointKind::Gateway)?,
        media_endpoint: endpoint("media", &from.media, service)?,
        static_cdn_endpoint: endpoint("static_cdn", &from.static_cdn, service)?,
        marketing_endpoint: endpoint("marketing", &from.marketing, service)?,
        admin_endpoint: endpoint("admin", &from.admin, service)?,
        invite_endpoint: endpoint("invite", &from.invite, service)?,
        gift_endpoint: endpoint("gift", &from.gift, service)?,
        web_app_endpoint: endpoint("webapp", &from.webapp, InstanceEndpointKind::Webapp)?,
        upload_relay_endpoint: from.upload_relay.as_ref().and_then(|value| normalize_instance_endpoint(value, service)),
        gif_provider: document.gif.provider,
        gif_provider_display_name: document.gif.display_name,
        gif_attribution_required: document.gif.attribution_required,
        api_code_version: document.api_code_version,
        features: document.features.keep_known(),
        registration: document.registration,
        community: document.community,
        services: document.services,
        public_push_vapid_key: document.push.public_vapid_key,
        limits: Rc::new(document.limits.expand()?),
        app_public: Rc::new(document.app_public),
        notice: document.notice,
        guild_badges: document.guild_badges.into(),
        guild_badges_partial: document.guild_badges_partial,
        custom_badges_version: document.custom_badges_version,
        built_in_guild_badge_images: document.built_in_guild_badge_images,
        hidden_built_in_guild_badges: BUILT_IN_GUILD_BADGE_KINDS
            .iter()
            .filter(|kind| document.hidden_built_in_guild_badges.iter().any(|hidden| hidden == *kind))
            .map(|kind| Str::Static(kind))
            .collect(),
    })
}

/// What Relay's own server answers (`relay-fluxer-bridge/src/discovery.rs`), for tests.
#[cfg(test)]
pub(crate) const RELAY_DOCUMENT: &str = r##"{
"codename":"tungsten","api_code_version":1,"version":"relay",
"endpoints":{"api":"http://relay-app.localhost/api","api_client":"http://relay-app.localhost/api","api_public":"http://relay-app.localhost/api",
"gateway":"ws://relay-app.localhost/gateway","media":"http://relay-app.localhost/media","static_cdn":"http://relay-app.localhost/static",
"marketing":"http://relay-app.localhost","admin":"http://relay-app.localhost/admin","invite":"http://relay-app.localhost/invite",
"gift":"http://relay-app.localhost/gift","webapp":"http://relay-app.localhost"},
"features":{"voice_enabled":true,"stripe_enabled":false,"self_hosted":true,"presigned_attachment_uploads":true,"emails_enabled":false,
"account_identity":"username","tag_style":"none","discovery_enabled":false,"interaction_tier":"unheard of"},
"gif":{"provider":"giphy","display_name":"GIPHY","attribution_required":true},
"registration":{"mode":"closed","admin_registration_urls_enabled":false},
"community":{"single_community":false,"single_community_guild_id":null,"direct_messages_disabled":true,"guild_create_access":true},
"services":{"gif_enabled":true,"youtube_enabled":false,"bluesky_enabled":false,"connection_providers":[]},
"limits":{"version":2,"traitDefinitions":[],"rules":[{"id":"relay","overrides":{"max_guild_emojis":250,"unknown":1}}],"defaultsHash":"relay"},
"push":{"public_vapid_key":null},
"app_public":{"branding":{"product_name":"Relay","icon_url":null,"theme_color":"#000","premium_page_color":"ABC"},
"setup":{"configured":true,"admin_url":null},"legal":{"terms_url":null,"privacy_url":null},"registration":{"collect_date_of_birth":false}}}"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_document_of_a_relay_server() {
        let snapshot = runtime_snapshot_from_discovery(RELAY_DOCUMENT).unwrap();
        assert_eq!(snapshot.media_endpoint, "http://relay-app.localhost/media");
        assert_eq!(snapshot.app_public.branding.product_name, "Relay");
        assert!(!snapshot.features.premium_enabled, "off where the server runs itself");
        assert!(snapshot.community.friends_disabled, "follows direct_messages_disabled");
        assert!(snapshot.community.personal_notes_enabled);
        assert_eq!(snapshot.features.interaction_tier, None);
        assert_eq!(snapshot.app_public.branding.theme_color, None);
        assert_eq!(snapshot.app_public.branding.premium_page_color.as_deref(), Some("#aabbcc"));
        let limits = &snapshot.limits.rules[0].limits;
        assert_eq!(limits["max_guild_emojis"], 250.0);
        assert_eq!(limits["feature_guild_create"], 0.0, "the rule stands on the defaults");
        assert!(!limits.contains_key("unknown"));
        assert!(runtime_snapshot_from_discovery("{}").is_err());
        assert!(runtime_snapshot_from_discovery(&RELAY_DOCUMENT.replace("ws://", "http://")).is_err());
    }
}
