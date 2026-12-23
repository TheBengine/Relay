// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/InstanceSnapshotStore.ts and packages/instance_bootstrap/src/Discovery.ts

//! The descriptions of servers that were asked for theirs, for an hour.

mod fetch;

pub use super::runtime_config_snapshot::runtime_snapshot_from_discovery;
use super::network_origin::{normalize_instance_endpoint, Address, InstanceEndpointKind};
use super::runtime_config_snapshot::{LimitConfigSnapshot, RuntimeConfigSnapshot};
use base::Str;
pub(crate) use fetch::fetch_text;
use rx::ObsMap;
use std::rc::Rc;

const SNAPSHOT_CACHE_TTL_MS: f64 = 60.0 * 60.0 * 1000.0;
const SNAPSHOT_CACHE_MAX_ENTRIES: usize = 256;
const INSTANCE_DISCOVERY_TIMEOUT_MS: u32 = 5000;
const INSTANCE_DISCOVERY_PATH: &str = "/.well-known/fluxer";
const CONVENTIONAL_ENDPOINT_PATH: &str = "/api";

#[derive(Clone, Debug, PartialEq)]
pub struct InstanceSnapshotResolution {
    pub snapshot: Rc<RuntimeConfigSnapshot>,
    pub instance_key: Str,
    pub product_name: Str,
}

#[derive(Clone, Debug, PartialEq)]
struct InstanceSnapshotEntry {
    snapshot: Rc<RuntimeConfigSnapshot>,
    discovery_url: Str,
    etag: Option<Str>,
    last_modified: Option<Str>,
    fetched_at: f64,
}

/// By what a server is told from others: the address of its API without a slash at the end.
pub fn runtime_instance_key(api_endpoint: &str) -> Option<Str> {
    let url = Address::parse(api_endpoint)?;
    let usable = matches!(url.protocol.as_str(), "http:" | "https:") && !url.has_credentials && url.search.is_empty() && url.hash.is_empty();
    usable.then(|| format!("{}{}", url.origin(), url.pathname.trim_end_matches('/')).into())
}

pub fn runtime_config_snapshots_are_same_instance(left: Option<&RuntimeConfigSnapshot>, right: Option<&RuntimeConfigSnapshot>) -> bool {
    let key = |snapshot: Option<&RuntimeConfigSnapshot>| snapshot.and_then(|snapshot| runtime_instance_key(&snapshot.api_endpoint));
    key(left).is_some() && key(left) == key(right)
}

fn page_origin() -> String {
    view::dom::window().location().origin().unwrap_or_default()
}

pub fn resolve_discovery_api_endpoint(input: &str) -> Result<Str, Str> {
    let normalized = normalize_instance_endpoint(input, InstanceEndpointKind::Api).filter(|endpoint| !endpoint.starts_with('/'));
    normalized.ok_or_else(|| format!("\"{input}\" is not a valid instance address").into())
}

/// Where a server may have its description, the likeliest first.
fn build_instance_discovery_candidates(input: &str) -> Vec<String> {
    let base = normalize_instance_endpoint(input, InstanceEndpointKind::Service);
    let Some(url) = base.and_then(|base| Address::parse(&base)) else { return Vec::new() };
    let own_path = if url.pathname == "/" { "" } else { &url.pathname };
    let mut candidates = Vec::new();
    for path in ["", own_path, CONVENTIONAL_ENDPOINT_PATH] {
        let candidate = format!("{}{path}{INSTANCE_DISCOVERY_PATH}", url.origin());
        if !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }
    candidates
}

/// A server reached under another name than the one it gives itself: its own endpoints move to where it was reached.
fn with_endpoints_on_serving_origin(url: &str, snapshot: RuntimeConfigSnapshot) -> RuntimeConfigSnapshot {
    let (Some(serving), Some(declared)) = (Address::parse(url), Address::parse(&snapshot.api_endpoint)) else { return snapshot };
    let moved = |endpoint: &Str| -> Str {
        let Some(at) = Address::parse(endpoint).filter(|at| at.host() == declared.host()) else { return endpoint.clone() };
        let secure = serving.protocol == "https:";
        let protocol = match (at.protocol.as_str(), secure) {
            ("ws:" | "wss:", true) => "wss:",
            ("ws:" | "wss:", false) => "ws:",
            _ => &serving.protocol,
        };
        let path = if at.pathname == "/" && !endpoint.ends_with('/') { "" } else { &at.pathname };
        format!("{protocol}//{}{path}{}", serving.host(), at.search).into()
    };
    RuntimeConfigSnapshot {
        api_endpoint: format!("{}{CONVENTIONAL_ENDPOINT_PATH}", serving.origin()).into(),
        gateway_endpoint: moved(&snapshot.gateway_endpoint),
        media_endpoint: moved(&snapshot.media_endpoint),
        upload_relay_endpoint: snapshot.upload_relay_endpoint.as_ref().map(moved),
        static_cdn_endpoint: moved(&snapshot.static_cdn_endpoint),
        web_app_endpoint: serving.origin().into(),
        ..snapshot
    }
}

/// The description that [`host::instance`] got from the server of this page.
pub fn snapshot_of_own_server(document: &serde_json::Value) -> Result<RuntimeConfigSnapshot, Str> {
    let snapshot = runtime_snapshot_from_discovery(&document.to_string())?;
    Ok(with_endpoints_on_serving_origin(&page_origin(), snapshot))
}

/// `requireDiscoveryDeclaresItsOwnOrigin`
fn declares_its_own_origin(url: &str, snapshot: &RuntimeConfigSnapshot) -> bool {
    let origin = |url: &str| Address::parse(url).map(|url| url.origin());
    origin(url).is_some() && origin(url) == origin(&snapshot.api_endpoint)
}

#[derive(Default)]
pub struct InstanceSnapshotStore {
    entries: ObsMap<Str, InstanceSnapshotEntry>,
}

impl InstanceSnapshotStore {
    pub fn get(&self, instance_key: &str) -> Option<Rc<RuntimeConfigSnapshot>> {
        self.entries.get(&Str::from(instance_key.to_string())).map(|entry| entry.snapshot)
    }

    pub fn get_for_instance_domain(&self, domain: &str) -> Option<Rc<RuntimeConfigSnapshot>> {
        let wanted = domain.trim().to_lowercase();
        if wanted.is_empty() {
            return None;
        }
        let at = |entry: &InstanceSnapshotEntry| Address::parse(&entry.snapshot.api_endpoint).is_some_and(|url| url.hostname == wanted);
        let mut found = self.entries.values().into_iter().filter(at).map(|entry| entry.snapshot);
        let first = found.next()?;
        // Two servers under one name: nobody knows which is meant.
        found.all(|other| runtime_config_snapshots_are_same_instance(Some(&first), Some(&other))).then_some(first)
    }

    pub fn get_for_api_endpoint(&self, api_endpoint: &str) -> Option<Rc<RuntimeConfigSnapshot>> {
        self.find_by(|entry| entry.snapshot.api_endpoint == api_endpoint).map(|(_, entry)| entry.snapshot)
    }

    pub fn discovery_url_for(&self, instance_key: &str) -> Option<Str> {
        self.entries.get(&Str::from(instance_key.to_string())).map(|entry| entry.discovery_url)
    }

    pub fn get_limits_for_instance(&self, domain: &str) -> Option<Rc<LimitConfigSnapshot>> {
        self.get_for_instance_domain(domain).map(|snapshot| snapshot.limits.clone())
    }

    fn find_by(&self, matches: impl Fn(&InstanceSnapshotEntry) -> bool) -> Option<(Str, InstanceSnapshotEntry)> {
        self.entries.with_all(|all| all.iter().find(|(_, entry)| matches(entry)).map(|(key, entry)| (key.clone(), entry.clone())))
    }

    pub async fn resolve(&self, input: &str) -> Result<InstanceSnapshotResolution, Str> {
        let api_endpoint = resolve_discovery_api_endpoint(input)?;
        let now = base::time::now();
        let fresh = |entry: &InstanceSnapshotEntry| {
            entry.snapshot.api_endpoint == api_endpoint && (0.0..=SNAPSHOT_CACHE_TTL_MS).contains(&(now - entry.fetched_at))
        };
        if let Some((instance_key, entry)) = rx::untracked(|| self.find_by(fresh)) {
            return Ok(Self::to_resolution(instance_key, &entry));
        }
        self.discover(&api_endpoint).await
    }

    pub async fn refresh(&self, input: &str) -> Result<InstanceSnapshotResolution, Str> {
        self.discover(&resolve_discovery_api_endpoint(input)?).await
    }

    fn to_resolution(instance_key: Str, entry: &InstanceSnapshotEntry) -> InstanceSnapshotResolution {
        let product_name = entry.snapshot.app_public.branding.product_name.clone();
        InstanceSnapshotResolution { snapshot: entry.snapshot.clone(), instance_key, product_name }
    }

    fn set_entry(&self, instance_key: Str, entry: InstanceSnapshotEntry) {
        rx::batch(|| {
            self.entries.remove(&instance_key);
            let keys = rx::untracked(|| self.entries.keys());
            if let Some(oldest) = keys.first().filter(|_| keys.len() >= SNAPSHOT_CACHE_MAX_ENTRIES) {
                self.entries.remove(oldest);
            }
            self.entries.insert(instance_key, entry);
        });
    }

    async fn discover(&self, api_endpoint: &str) -> Result<InstanceSnapshotResolution, Str> {
        let own_origin = page_origin();
        let on_own_origin = Address::parse(api_endpoint).is_some_and(|url| url.origin() == own_origin);
        let known = rx::untracked(|| self.find_by(|entry| entry.snapshot.api_endpoint == api_endpoint))
            .filter(|(_, entry)| on_own_origin && (entry.etag.is_some() || entry.last_modified.is_some()));
        let mut attempts = Vec::new();
        for url in build_instance_discovery_candidates(api_endpoint) {
            match self.request(&url, known.as_ref(), on_own_origin).await {
                Ok(resolution) => return Ok(resolution),
                Err(reason) => attempts.push(format!("{url}: {reason}")),
            }
        }
        Err(format!("Instance discovery failed ({})", attempts.join("; ")).into())
    }

    async fn request(
        &self,
        url: &str,
        known: Option<&(Str, InstanceSnapshotEntry)>,
        adopt_serving_origin: bool,
    ) -> Result<InstanceSnapshotResolution, Str> {
        let mut headers = vec![("Accept", Str::Static("application/json"))];
        if let Some((_, entry)) = known {
            headers.extend(entry.etag.clone().map(|etag| ("If-None-Match", etag)));
            headers.extend(entry.last_modified.clone().map(|at| ("If-Modified-Since", at)));
        }
        let answer = fetch_text(url, &headers, INSTANCE_DISCOVERY_TIMEOUT_MS).await?;
        if let (304, Some((instance_key, entry))) = (answer.status, known) {
            let entry = InstanceSnapshotEntry { fetched_at: base::time::now(), ..entry.clone() };
            self.set_entry(instance_key.clone(), entry.clone());
            return Ok(Self::to_resolution(instance_key.clone(), &entry));
        }
        if answer.status != 200 {
            return Err(format!("responded HTTP {}", answer.status).into());
        }
        if !answer.content_type.as_ref().is_some_and(|kind| kind.to_lowercase().contains("json")) {
            return Err("responded without a JSON content type".into());
        }
        let mut snapshot = runtime_snapshot_from_discovery(&answer.text)?;
        if adopt_serving_origin {
            snapshot = with_endpoints_on_serving_origin(url, snapshot);
        }
        if !declares_its_own_origin(url, &snapshot) {
            return Err(format!("declares another origin than its own (\"{}\")", snapshot.api_endpoint).into());
        }
        let unusable = || Str::from(format!("{url} advertised an unusable API endpoint (\"{}\")", snapshot.api_endpoint));
        let instance_key = runtime_instance_key(&snapshot.api_endpoint).ok_or_else(unusable)?;
        let entry = InstanceSnapshotEntry {
            snapshot: Rc::new(snapshot),
            discovery_url: url.to_string().into(),
            etag: answer.etag,
            last_modified: answer.last_modified,
            fetched_at: base::time::now(),
        };
        self.set_entry(instance_key.clone(), entry.clone());
        Ok(Self::to_resolution(instance_key, &entry))
    }
}

rx::store!(pub fn instance_snapshot_store() -> InstanceSnapshotStore = InstanceSnapshotStore::default(););

#[cfg(test)]
mod tests {
    use super::super::runtime_config_snapshot::RELAY_DOCUMENT;
    use super::*;

    #[test]
    fn endpoints_move_to_where_the_server_was_reached() {
        let snapshot = runtime_snapshot_from_discovery(RELAY_DOCUMENT).unwrap();
        let moved = with_endpoints_on_serving_origin("https://relay.example:8443/api/.well-known/fluxer", snapshot.clone());
        assert_eq!(moved.api_endpoint, "https://relay.example:8443/api");
        assert_eq!(moved.gateway_endpoint, "wss://relay.example:8443/gateway");
        assert_eq!(moved.media_endpoint, "https://relay.example:8443/media");
        assert_eq!(moved.web_app_endpoint, "https://relay.example:8443");
        assert_eq!(moved.invite_endpoint, "http://relay-app.localhost/invite");
        assert!(!declares_its_own_origin("https://relay.example/x", &snapshot));
        assert_eq!(runtime_instance_key("HTTPS://A.b/api/").as_deref(), Some("https://a.b/api"));
        assert_eq!(runtime_instance_key("https://a.b/api?x=1"), None);
        assert_eq!(
            build_instance_discovery_candidates("https://a.b/api"),
            ["https://a.b/.well-known/fluxer", "https://a.b/api/.well-known/fluxer"]
        );
    }
}
