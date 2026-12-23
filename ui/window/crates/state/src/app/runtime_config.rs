// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/RuntimeConfig.ts and GifProviderConfig.ts

//! What the server offers. The handing over between desktop processes, the setup and the
//! administration of a Fluxer server are left out. Before the server has answered every
//! getter gives what a Relay server without extras would say, where the source throws.

use super::account_identity_features as identity;
use super::discovery_features::{discovery_enabled_of, is_discovery_available};
use super::instance_snapshot_store::{instance_snapshot_store, own_api_endpoint, runtime_instance_key, InstanceSnapshotResolution};
use super::network_origin::{is_official_instance_host, normalize_instance_endpoint, Address, InstanceEndpointKind, OFFICIAL_INSTANCE_DISPLAY_HOST};
pub use super::runtime_config_snapshot::RuntimeConfigSnapshot;
use super::runtime_config_snapshot::{
    InstanceAppPublic, InstanceBuiltInGuildBadgeImages, InstanceCommunity, InstanceConnectionProvider, InstanceFeatures,
    InstanceGuildBadge, InstanceNotice, InstanceServices, LimitConfigSnapshot,
};
use base::constants::account_config_constants::{
    email_code_availability, email_delivery_states, guild_join_gates, interaction_tier_modes, verification_bases,
};
use base::constants::app_constants::API_CODE_VERSION;
use base::{Id, Str};
use rx::Obs;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
struct GifProviderOverride {
    instance_key: Str,
    name: Str,
    display_name: Str,
    attribution_required: bool,
}

#[derive(Default)]
pub struct RuntimeConfigStore {
    active: Obs<Option<Rc<RuntimeConfigSnapshot>>>,
    gif_provider_override: Obs<Option<GifProviderOverride>>,
    pending_revalidation: RefCell<Option<js_sys::Promise>>,
}

thread_local! {
    static BEFORE_THE_ANSWER: Rc<RuntimeConfigSnapshot> = Rc::default();
}

pub fn describe_api_endpoint(endpoint: &str) -> Str {
    let Some(normalized) = normalize_instance_endpoint(endpoint, InstanceEndpointKind::Api) else { return endpoint.to_string().into() };
    let Some(without_scheme) = normalized.strip_prefix("https://") else { return normalized.clone() };
    let (host, path) = without_scheme.split_at(without_scheme.find('/').unwrap_or(without_scheme.len()));
    if is_official_instance_host(host) {
        return format!("{OFFICIAL_INSTANCE_DISPLAY_HOST}{path}").into();
    }
    without_scheme.to_string().into()
}

fn assert_code_version(version: u32) -> Result<(), Str> {
    if version == 0 {
        return Err(format!("Invalid server code version: {version}").into());
    }
    if version < API_CODE_VERSION {
        return Err(format!("Incompatible server (code version {version}); this client requires {API_CODE_VERSION}.").into());
    }
    Ok(())
}

macro_rules! endpoints {
    ($($name:ident)*) => {$(
        pub fn $name(&self) -> Str {
            self.active.with(|active| match active {
                Some(snapshot) => snapshot.$name.clone(),
                None => Str::EMPTY,
            })
        }
    )*};
}
macro_rules! flags {
    ($($name:ident = $part:ident.$key:ident;)*) => {$(
        pub fn $name(&self) -> bool {
            self.read(|snapshot| snapshot.$part.$key)
        }
    )*};
}

impl RuntimeConfigStore {
    endpoints! {
        api_endpoint api_public_endpoint gateway_endpoint media_endpoint static_cdn_endpoint marketing_endpoint
        admin_endpoint invite_endpoint gift_endpoint web_app_endpoint
    }
    flags! {
        premium_enabled = features.premium_enabled;
        stripe_enabled = features.stripe_enabled;
        stripe_serviceable = features.stripe_serviceable;
        emails_enabled = features.emails_enabled;
        single_community_enabled = community.single_community;
        direct_messages_disabled = community.direct_messages_disabled;
        friends_disabled = community.friends_disabled;
        personal_notes_enabled = community.personal_notes_enabled;
        gif_enabled = services.gif_enabled;
        bluesky_connections_enabled = services.bluesky_enabled;
    }

    fn read<R>(&self, read: impl FnOnce(&RuntimeConfigSnapshot) -> R) -> R {
        read(&self.get_snapshot())
    }

    pub fn get_snapshot_or_null(&self) -> Option<Rc<RuntimeConfigSnapshot>> {
        self.active.get()
    }

    pub fn get_snapshot(&self) -> Rc<RuntimeConfigSnapshot> {
        self.active.get().unwrap_or_else(|| BEFORE_THE_ANSWER.with(Rc::clone))
    }

    /// The API as it is really asked; only Fluxer's desktop app has another one than `api_endpoint`.
    pub fn transport_api_endpoint(&self) -> Str {
        self.api_endpoint()
    }

    pub fn upload_relay_endpoint(&self) -> Option<Str> {
        self.read(|snapshot| snapshot.upload_relay_endpoint.clone())
    }

    fn active_gif_provider_override(&self) -> Option<GifProviderOverride> {
        let info = self.gif_provider_override.get()?;
        let snapshot = self.active.get()?;
        (runtime_instance_key(&snapshot.api_endpoint).as_ref() == Some(&info.instance_key)).then_some(info)
    }

    pub fn gif_provider(&self) -> Str {
        self.active_gif_provider_override().map_or_else(|| self.read(|snapshot| snapshot.gif_provider.clone()), |info| info.name)
    }

    pub fn gif_provider_display_name(&self) -> Str {
        let own = || self.read(|snapshot| snapshot.gif_provider_display_name.clone());
        self.active_gif_provider_override().map_or_else(own, |info| info.display_name)
    }

    pub fn gif_attribution_required(&self) -> bool {
        let own = || self.read(|snapshot| snapshot.gif_attribution_required);
        self.active_gif_provider_override().map_or_else(own, |info| info.attribution_required)
    }

    /// What the headers of an answer say about who found the GIFs.
    pub fn apply_gif_provider_headers(&self, name: &str, display_name: Option<&str>, attribution_required: Option<bool>) {
        let key = rx::untracked(|| self.active.get()).and_then(|snapshot| runtime_instance_key(&snapshot.api_endpoint));
        let Some(instance_key) = key else { return };
        let info = GifProviderOverride {
            instance_key,
            name: name.to_string().into(),
            display_name: display_name.filter(|name| !name.is_empty()).unwrap_or(name).to_string().into(),
            attribution_required: attribution_required.unwrap_or(false),
        };
        let same = rx::untracked(|| {
            self.gif_provider() == info.name
                && self.gif_provider_display_name() == info.display_name
                && self.gif_attribution_required() == info.attribution_required
        });
        if !same {
            self.gif_provider_override.set(Some(info));
        }
    }

    pub fn api_code_version(&self) -> u32 {
        self.read(|snapshot| snapshot.api_code_version)
    }
    pub fn features(&self) -> InstanceFeatures {
        self.read(|snapshot| snapshot.features.clone())
    }
    pub fn community(&self) -> InstanceCommunity {
        self.read(|snapshot| snapshot.community.clone())
    }
    pub fn services(&self) -> InstanceServices {
        self.read(|snapshot| snapshot.services.clone())
    }
    pub fn limits(&self) -> Rc<LimitConfigSnapshot> {
        self.read(|snapshot| snapshot.limits.clone())
    }
    pub fn app_public(&self) -> Rc<InstanceAppPublic> {
        self.read(|snapshot| snapshot.app_public.clone())
    }

    pub fn apply_snapshot(&self, snapshot: RuntimeConfigSnapshot) -> Result<(), Str> {
        if runtime_instance_key(&snapshot.api_endpoint).is_none() {
            return Err(format!("Runtime snapshot has no usable instance key (apiEndpoint: \"{}\")", snapshot.api_endpoint).into());
        }
        assert_code_version(snapshot.api_code_version)?;
        self.active.set(Some(Rc::new(snapshot)));
        Ok(())
    }

    /// Asks the server that this page came from and goes by its answer.
    pub async fn load(&self) -> Result<(), Str> {
        let resolution = self.resolve_endpoint(&own_api_endpoint()).await?;
        self.apply_snapshot((*resolution.snapshot).clone())
    }

    pub async fn resolve_endpoint(&self, input: &str) -> Result<InstanceSnapshotResolution, Str> {
        let resolution = instance_snapshot_store().resolve(input).await?;
        assert_code_version(resolution.snapshot.api_code_version)?;
        Ok(resolution)
    }

    pub async fn refresh_discovery(&self) -> Result<(), Str> {
        let current = self.active.get_untracked().ok_or("No instance runtime is active")?;
        let fresh = instance_snapshot_store().refresh(&current.api_endpoint).await?.snapshot;
        self.adopt_refreshed(&fresh);
        Ok(())
    }

    /// What may change while the window is open.
    fn adopt_refreshed(&self, fresh: &RuntimeConfigSnapshot) {
        let Some(active) = self.active.get_untracked() else { return };
        if runtime_instance_key(&fresh.api_endpoint) != runtime_instance_key(&active.api_endpoint) {
            return;
        }
        self.active.set(Some(Rc::new(RuntimeConfigSnapshot {
            features: fresh.features.clone(),
            app_public: fresh.app_public.clone(),
            notice: fresh.notice.clone(),
            guild_badges: fresh.guild_badges.clone(),
            guild_badges_partial: fresh.guild_badges_partial,
            custom_badges_version: fresh.custom_badges_version.clone(),
            built_in_guild_badge_images: fresh.built_in_guild_badge_images.clone(),
            hidden_built_in_guild_badges: fresh.hidden_built_in_guild_badges.clone(),
            limits: fresh.limits.clone(),
            ..(*active).clone()
        })));
    }

    /// `refresh_discovery`, once for all who ask at the same time.
    pub async fn revalidate_discovery(&'static self) -> Result<(), Str> {
        let pending = self.pending_revalidation.borrow().clone();
        let promise = pending.unwrap_or_else(|| {
            let promise = wasm_bindgen_futures::future_to_promise(async move {
                let result = self.refresh_discovery().await;
                self.pending_revalidation.borrow_mut().take();
                match result {
                    Ok(()) => Ok(wasm_bindgen::JsValue::UNDEFINED),
                    Err(error) => Err(error.as_str().into()),
                }
            });
            *self.pending_revalidation.borrow_mut() = Some(promise.clone());
            promise
        });
        let done = wasm_bindgen_futures::JsFuture::from(promise).await;
        done.map(|_| ()).map_err(|error| error.as_string().unwrap_or_default().into())
    }

    pub fn web_app_base_url(&self) -> Str {
        self.web_app_endpoint()
    }
    pub fn status_page_url(&self) -> Str {
        self.app_public().branding.status_page_url.clone().unwrap_or_default()
    }
    pub fn status_page_instatus(&self) -> bool {
        self.app_public().branding.status_page_instatus
    }
    pub fn is_self_hosted(&self) -> bool {
        self.read(|snapshot| snapshot.features.self_hosted)
    }
    pub fn discovery_enabled(&self) -> bool {
        self.read(|snapshot| discovery_enabled_of(&snapshot.features))
    }
    pub fn discovery_available(&self) -> bool {
        self.read(|snapshot| is_discovery_available(&snapshot.features, &snapshot.community))
    }
    /// `AccountIdentityModes`
    pub fn account_identity(&self) -> Str {
        self.read(|snapshot| identity::account_identity_of(&snapshot.features))
    }
    /// `EmailDeliveryStates`
    pub fn email_delivery_state(&self) -> Str {
        self.read(|snapshot| {
            let features = &snapshot.features;
            features.email_delivery_state.clone().unwrap_or(Str::Static(match () {
                _ if identity::uses_username_sign_in(features) => email_delivery_states::OFF_USERNAME_MODE,
                _ if features.emails_enabled => email_delivery_states::ON,
                _ => email_delivery_states::OFF_DISABLED,
            }))
        })
    }
    /// `VerificationBases` without `AUTO`.
    pub fn verification_basis(&self) -> Str {
        if let Some(basis) = self.read(|snapshot| snapshot.features.verification_basis.clone()) {
            return basis;
        }
        let by_email = !self.uses_username_sign_in() && self.email_delivery_state() == email_delivery_states::ON;
        Str::Static(if by_email { verification_bases::CONFIRMED_EMAIL } else { verification_bases::LOCAL_CREDENTIAL })
    }
    /// `verificationBasis` is `local_credential`.
    pub fn verifies_by_local_credential(&self) -> bool {
        self.verification_basis() == verification_bases::LOCAL_CREDENTIAL
    }
    /// `InteractionTierModes`
    pub fn interaction_tier(&self) -> Str {
        self.read(|snapshot| snapshot.features.interaction_tier.clone()).unwrap_or(Str::Static(interaction_tier_modes::LEGACY))
    }
    /// `GuildJoinGates`
    pub fn guild_join_gate(&self) -> Str {
        self.read(|snapshot| snapshot.features.guild_join_gate.clone()).unwrap_or(Str::Static(guild_join_gates::ALWAYS))
    }
    /// `EmailCodeAvailability`
    pub fn email_code_availability_for(&self, has_email: bool, email_verified: bool) -> Str {
        Str::Static(match () {
            _ if self.uses_username_sign_in() => email_code_availability::IDENTITY_MODE_USERNAME,
            _ if self.email_delivery_state() != email_delivery_states::ON => email_code_availability::DELIVERY_OFF,
            _ if !has_email || !email_verified => email_code_availability::NO_OWNED_EMAIL,
            _ => email_code_availability::AVAILABLE,
        })
    }
    pub fn uses_username_sign_in(&self) -> bool {
        self.read(|snapshot| identity::uses_username_sign_in(&snapshot.features))
    }
    /// `TagStyles`
    pub fn tag_style(&self) -> Str {
        self.read(|snapshot| identity::tag_style_of(&snapshot.features))
    }
    pub fn uses_unique_usernames(&self) -> bool {
        self.read(|snapshot| identity::uses_unique_usernames(&snapshot.features))
    }
    pub fn product_name(&self) -> Str {
        self.app_public().branding.product_name.clone()
    }
    pub fn terms_url(&self) -> Option<Str> {
        self.app_public().legal.terms_url.clone()
    }
    pub fn privacy_url(&self) -> Option<Str> {
        self.app_public().legal.privacy_url.clone()
    }
    pub fn guidelines_url(&self) -> Option<Str> {
        self.app_public().legal.guidelines_url.clone()
    }
    pub fn requires_self_hosted_setup(&self) -> bool {
        self.active.get().is_some_and(|snapshot| snapshot.features.self_hosted && !snapshot.app_public.setup.configured)
    }
    pub fn single_community_guild_id(&self) -> Option<Id> {
        self.read(|snapshot| snapshot.community.single_community_guild_id.filter(|_| snapshot.community.single_community))
    }
    pub fn dm_picker_available(&self) -> bool {
        !self.direct_messages_disabled() && !self.friends_disabled()
    }
    pub fn instance_notice(&self) -> Option<InstanceNotice> {
        self.read(|snapshot| snapshot.notice.clone())
    }
    pub fn guild_badges(&self) -> Rc<[InstanceGuildBadge]> {
        self.read(|snapshot| snapshot.guild_badges.clone())
    }
    pub fn guild_badges_partial(&self) -> bool {
        self.read(|snapshot| snapshot.guild_badges_partial)
    }
    pub fn custom_badges_version(&self) -> Option<Str> {
        self.read(|snapshot| snapshot.custom_badges_version.clone())
    }
    pub fn built_in_guild_badge_images(&self) -> InstanceBuiltInGuildBadgeImages {
        self.read(|snapshot| snapshot.built_in_guild_badge_images.clone())
    }
    pub fn hidden_built_in_guild_badges(&self) -> Rc<[Str]> {
        self.read(|snapshot| snapshot.hidden_built_in_guild_badges.clone())
    }
    pub fn connection_providers(&self) -> Vec<InstanceConnectionProvider> {
        self.services().connection_providers
    }
    pub fn marketing_host(&self) -> Str {
        Address::parse(&self.marketing_endpoint()).map(|url| url.host()).unwrap_or_default().into()
    }
    /// `relay.example/invite`
    pub fn invite_url_base(&self) -> Str {
        url_base(&self.invite_endpoint())
    }
    pub fn gift_url_base(&self) -> Str {
        url_base(&self.gift_endpoint())
    }
    /// Only Fluxer's own service has moved.
    pub fn moved_web_app_hosts(&self) -> Vec<Str> {
        Vec::new()
    }
    pub fn local_instance_domain(&self) -> Str {
        Address::parse(&self.api_endpoint()).map(|url| url.hostname).unwrap_or_default().into()
    }
}

fn url_base(endpoint: &str) -> Str {
    let Some(url) = Address::parse(endpoint) else { return Str::EMPTY };
    let path = if url.pathname == "/" { "" } else { &url.pathname };
    format!("{}{path}", url.host()).into()
}

rx::store!(pub fn runtime_config() -> RuntimeConfigStore = RuntimeConfigStore::default(););

#[cfg(test)]
mod tests {
    use super::super::runtime_config_snapshot::{runtime_snapshot_from_discovery, RELAY_DOCUMENT};
    use super::*;

    #[test]
    fn getters_follow_the_document() {
        let config = RuntimeConfigStore::default();
        assert!(config.get_snapshot_or_null().is_none() && config.is_self_hosted() && config.media_endpoint().is_empty());
        config.apply_snapshot(runtime_snapshot_from_discovery(RELAY_DOCUMENT).unwrap()).unwrap();
        assert_eq!(config.invite_url_base(), "relay-app.localhost/invite");
        assert_eq!(config.local_instance_domain(), "relay-app.localhost");
        assert!(config.uses_unique_usernames() && config.verifies_by_local_credential() && !config.dm_picker_available());
        config.apply_gif_provider_headers("klipy", Some("KLIPY"), None);
        assert_eq!(config.gif_provider_display_name(), "KLIPY");
        assert!(!config.gif_attribution_required());

        let mail = RELAY_DOCUMENT.replace(r#""account_identity":"username","tag_style":"none","#, "");
        let fresh = runtime_snapshot_from_discovery(&mail.replace("GIPHY", "Other").replace(r#""emails_enabled":false"#, r#""emails_enabled":true"#));
        config.adopt_refreshed(&fresh.unwrap());
        assert_eq!(config.get_snapshot().gif_provider_display_name, "GIPHY", "only some parts are refreshed");
        assert_eq!(config.verification_basis(), "confirmed_email");
        assert_eq!(config.tag_style(), "random");
        assert_eq!(config.email_code_availability_for(true, false), "no_owned_email");
        assert_eq!(describe_api_endpoint("https://web.fluxer.app/api"), "fluxer.com/api");
    }
}
