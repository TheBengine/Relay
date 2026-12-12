//! The `/.well-known/fluxer` document: how the client learns its endpoints,
//! Relay's name, and which Fluxer-only features are switched off.
//!
//! Field notes are in `docs/fluxer-bridge/gateway-protocol.md` section 7 and
//! `docs/fluxer-bridge/host-and-rest.md`.

use serde_json::{json, Value};

/// Switches the area threads turn on as their part starts to work.
#[derive(Clone, Debug, PartialEq)]
pub struct Features {
    pub voice: bool,
    pub direct_messages: bool,
    pub friends: bool,
    pub personal_notes: bool,
    pub create_communities: bool,
    pub gifs: bool,
    /// Limits that differ from the client's built-in defaults, by Fluxer's
    /// limit key (for example `max_guild_emojis`). Sent as one rule that
    /// applies to everyone.
    pub limits: std::collections::BTreeMap<&'static str, u64>,
}

impl Features {
    /// Stage 1: read-only communities, nothing else.
    pub fn stage_one() -> Self {
        Self {
            voice: false,
            direct_messages: false,
            friends: false,
            personal_notes: false,
            create_communities: false,
            gifs: false,
            limits: std::collections::BTreeMap::new(),
        }
    }
}

/// `origin` is the page's own origin without a trailing slash, for example
/// `http://relay-app.localhost`. `gateway` is the `ws://` or `wss://` URL the
/// client opens (the window replaces `WebSocket`, so it never leaves the app).
pub fn document(origin: &str, gateway: &str, features: &Features) -> Value {
    let origin = origin.trim_end_matches('/');
    // Version 2 rules carry `overrides` on top of the client's defaults.
    let rules = if features.limits.is_empty() {
        json!([])
    } else {
        json!([{"id": "relay", "overrides": features.limits}])
    };
    json!({
        "codename": "tungsten",
        "api_code_version": 1,
        "version": "relay",
        "endpoints": {
            "api": format!("{origin}/api"),
            "api_client": format!("{origin}/api"),
            "api_public": format!("{origin}/api"),
            "gateway": gateway,
            "media": format!("{origin}/media"),
            "static_cdn": format!("{origin}/static"),
            "marketing": origin,
            "admin": format!("{origin}/admin"),
            "invite": format!("{origin}/invite"),
            "gift": format!("{origin}/gift"),
            "webapp": origin
        },
        "captcha": {"provider": "none"},
        "features": {
            "voice_enabled": features.voice,
            "stripe_enabled": false,
            "premium_enabled": false,
            "stripe_serviceable": false,
            "self_hosted": true,
            "presigned_attachment_uploads": true,
            "proxy_attachments_through_api": false,
            "emails_enabled": false,
            "phone_verification_enabled": false,
            // Missing means true in Fluxer's schema, so it is always sent.
            "discovery_enabled": false,
            "desktop_modules_enabled": false,
            "account_identity": "username",
            "tag_style": "none",
            "identifier_first": false,
            "instant_accounts": false,
            "email_codes": false,
            "date_of_birth_step": false,
            "instant_account_availability": "registration_closed",
            "email_delivery_state": "off_username_mode",
            "verification_basis": "local_credential"
        },
        // `provider` must be a non-empty string even with GIFs off. Relay's
        // community hosts proxy GIPHY.
        "gif": if features.gifs {
            json!({"provider": "giphy", "display_name": "GIPHY", "attribution_required": true})
        } else {
            json!({"provider": "none", "display_name": "None", "attribution_required": false})
        },
        "sso": {
            "enabled": false,
            "enforced": false,
            "username_from_provider": false,
            "display_name": null,
            "button_label": null,
            "redirect_uri": format!("{origin}/sso/callback"),
            "available": false
        },
        "registration": {"mode": "closed", "admin_registration_urls_enabled": false},
        "community": {
            "single_community": false,
            "single_community_guild_id": null,
            "direct_messages_disabled": !features.direct_messages,
            "friends_disabled": !features.friends,
            "personal_notes_enabled": features.personal_notes,
            "guild_create_access": features.create_communities
        },
        "services": {
            "gif_enabled": features.gifs,
            "youtube_enabled": false,
            "bluesky_enabled": false,
            "connection_providers": []
        },
        "limits": {"version": 2, "traitDefinitions": [], "rules": rules, "defaultsHash": "relay"},
        "push": {"public_vapid_key": null},
        "app_public": {
            "branding": {
                "product_name": "Relay",
                "icon_url": null,
                "symbol_url": null,
                "logo_url": null,
                "wordmark_url": null,
                "favicon_url": null,
                "favicon_dark_url": null,
                "theme_color": null,
                "status_page_url": null,
                "status_page_instatus": false,
                "status_page_incident_history_url": null,
                "premium_product_name": "Premium",
                "premium_info_url": null,
                "sign_in_backdrop_url": null,
                "premium_page_color": null,
                "premium_showcase_expressions_url": null,
                "premium_showcase_profile_url": null,
                "premium_showcase_stream_url": null,
                "premium_showcase_upload_url": null,
                "custom_css": null,
                "upload_limit_message": null,
                "trusted_domains": []
            },
            // Without this the client shows Fluxer's self-hosting setup screen.
            "setup": {"configured": true, "admin_url": null},
            "legal": {"terms_url": null, "privacy_url": null, "guidelines_url": null},
            "registration": {"collect_date_of_birth": false}
        },
        "age_policy": {"geos": []}
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_names_relay_and_keeps_every_endpoint_on_the_page_origin() {
        let doc = document(
            "http://relay-app.localhost/",
            "ws://relay-app.localhost/gateway",
            &Features::stage_one(),
        );
        assert_eq!(doc["app_public"]["branding"]["product_name"], "Relay");
        assert_eq!(doc["codename"], "tungsten");
        assert!(doc["api_code_version"].as_u64().unwrap() >= 1);
        let endpoints = doc["endpoints"].as_object().unwrap();
        for name in [
            "api",
            "api_client",
            "api_public",
            "media",
            "static_cdn",
            "marketing",
            "admin",
            "invite",
            "gift",
            "webapp",
        ] {
            let url = endpoints[name].as_str().unwrap();
            assert!(
                url.starts_with("http://relay-app.localhost"),
                "{name}: {url}"
            );
            assert!(!url.contains("//api"), "{name}: {url}");
        }
        assert_eq!(endpoints["gateway"], "ws://relay-app.localhost/gateway");
    }

    #[test]
    fn fluxer_only_features_are_off_and_the_setup_screen_is_skipped() {
        let doc = document("http://o", "ws://o/gateway", &Features::stage_one());
        assert_eq!(doc["registration"]["mode"], "closed");
        assert_eq!(doc["features"]["discovery_enabled"], false);
        assert_eq!(doc["features"]["premium_enabled"], false);
        assert_eq!(doc["features"]["stripe_enabled"], false);
        assert_eq!(doc["app_public"]["setup"]["configured"], true);
        assert_eq!(doc["community"]["direct_messages_disabled"], true);
        assert_eq!(doc["community"]["friends_disabled"], true);
        assert_ne!(doc["gif"]["provider"], "");
        for key in [
            "icon_url",
            "symbol_url",
            "logo_url",
            "wordmark_url",
            "favicon_url",
            "theme_color",
        ] {
            assert!(doc["app_public"]["branding"].get(key).is_some(), "{key}");
        }
    }

    #[test]
    fn an_area_can_switch_its_feature_on() {
        let mut features = Features::stage_one();
        features.friends = true;
        features.voice = true;
        let doc = document("http://o", "ws://o/gateway", &features);
        assert_eq!(doc["community"]["friends_disabled"], false);
        assert_eq!(doc["features"]["voice_enabled"], true);
    }

    #[test]
    fn an_area_can_raise_a_limit_with_one_rule_for_everyone() {
        let mut features = Features::stage_one();
        assert_eq!(
            document("http://o", "ws://o/gateway", &features)["limits"]["rules"],
            json!([])
        );
        features.limits.insert("max_guild_emojis", 250);
        features.limits.insert("max_guild_stickers", 250);
        let doc = document("http://o", "ws://o/gateway", &features);
        assert_eq!(doc["limits"]["version"], 2);
        assert_eq!(
            doc["limits"]["rules"],
            json!([{"id": "relay", "overrides": {"max_guild_emojis": 250, "max_guild_stickers": 250}}])
        );
    }
}
