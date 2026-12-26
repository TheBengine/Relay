//! Keep the canonical HTTPS origin for identity, storage and recovery. Once a
//! signed-in service offers its own Iroh endpoint, map only that service's API.
//! Never change the issuer, a sibling service, or the user's saved credentials.
use crate::iroh_route::{self, SavedIroh};
use crate::route_choice::ConnectionMode;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    LazyLock, RwLock,
};

static PREFER: AtomicBool = AtomicBool::new(true);
static ACTIVE: LazyLock<RwLock<Vec<Binding>>> = LazyLock::new(Default::default);

pub(crate) fn set_mode(mode: ConnectionMode) {
    PREFER.store(
        matches!(mode, ConnectionMode::PreferIroh | ConnectionMode::Iroh),
        Ordering::Release,
    );
}

struct Binding {
    origin: String,
    endpoint: String,
    server_id: String,
}

impl Binding {
    fn map(&self, address: &str) -> Option<String> {
        let (scheme, tail) = address.split_once("://")?;
        let scheme = match scheme {
            "https" => "http",
            "wss" => "ws",
            _ => return None,
        };
        let rest = tail.strip_prefix(self.origin.strip_prefix("https://")?)?;
        if !matches!(rest, "" | "/" | "/health") && !rest.starts_with("/api/") {
            return None;
        }
        Some(format!("{scheme}://{}.iroh:4580{rest}", self.endpoint))
    }
}

pub(crate) fn mapped(address: &str) -> Option<String> {
    if !address.starts_with("https://") && !address.starts_with("wss://") {
        return None;
    }
    ACTIVE
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find_map(|r| r.map(address))
}

/// Attempts in a row that may fail over Iroh before the service goes back to
/// its own HTTPS address.
pub(crate) const MAX_FAILURES: u32 = 3;

/// Iroh stopped answering for this service: use its own HTTPS address again.
/// The account, session and storage always belonged to that address, so nothing
/// else changes. The next sign-in may choose Iroh again. Returns whether the
/// service was on Iroh.
pub(crate) fn fall_back(origin: &str) -> bool {
    let mut active = ACTIVE.write().unwrap_or_else(|e| e.into_inner());
    let before = active.len();
    active.retain(|route| route.origin != origin);
    active.len() != before
}

pub(crate) fn clear() {
    ACTIVE.write().unwrap_or_else(|e| e.into_inner()).clear();
}

#[derive(serde::Deserialize)]
struct Offer {
    server_id: String,
    people: bool,
    route: SavedIroh,
}

fn validate(offer: &Offer, id: &str, people: bool) -> Result<(), String> {
    if offer.server_id != id || offer.people != people {
        return Err("The transport belongs to a different service.".into());
    }
    offer.route.to_invitation()?;
    Ok(())
}

pub(crate) fn prefer(
    http: &reqwest::blocking::Client,
    origin: &str,
    session: &str,
    bootstrap: &relay_protocol::Bootstrap,
) -> Result<(), String> {
    crate::turn_access::signed_in(origin, session, bootstrap);
    if !origin.starts_with("https://")
        || !PREFER.load(Ordering::Acquire)
        || !bootstrap.capabilities.iter().any(|c| c == "iroh-host-v1")
        || !iroh_route::available()
        || mapped(origin).is_some()
    {
        return Ok(());
    }
    let people = bootstrap.capabilities.iter().any(|c| c == "people-v1");
    if people {
        let configured = crate::central_account::Provider::configured()
            .ok()
            .flatten()
            .and_then(|provider| provider.people_url().ok());
        if configured.as_deref() != Some(origin) {
            return Ok(());
        }
    }
    let response = http
        .get(format!("{origin}/api/transport/iroh"))
        .bearer_auth(session)
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .map_err(|_| "Iroh discovery unavailable.")?;
    if !response.status().is_success() {
        return Err("Iroh discovery unavailable.".into());
    }
    let offer: Offer = crate::network::read_json(response, 4096)?;
    validate(&offer, &bootstrap.server_id, people)?;
    activate(origin, offer.route, &offer.server_id)
}

pub(crate) fn activate(origin: &str, saved: SavedIroh, id: &str) -> Result<(), String> {
    if !origin.starts_with("https://") || crate::community::normalize_url(origin)? != origin {
        return Err("Invalid service origin.".into());
    }
    let address = saved.address();
    // Do not replace an invitation to another host or send credentials on a probe.
    let probe = iroh_route::PreparedRoute::open(&saved, id)?;
    crate::embedded_network::verify_route_identity(&probe.gateway()?, id)?;
    drop(probe);
    iroh_route::register_proved(&saved, id)?;
    iroh_route::ensure_route(&address)?;
    iroh_route::bind_identity(&address, id)?;
    let mut active = ACTIVE.write().map_err(|_| "The connection is busy.")?;
    if active.len() >= 64
        || active.iter().any(|b| {
            b.origin == origin
                || (b.endpoint == saved.endpoint_id && b.server_id != id)
        })
    {
        return Err("This route is already in use.".into());
    }
    active.push(Binding {
        origin: origin.to_owned(),
        endpoint: saved.endpoint_id,
        server_id: id.to_owned(),
    });
    active.sort_by_key(|r| std::cmp::Reverse(r.origin.len()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_bound_service_moves_to_iroh() {
        let b = Binding {
            origin: "https://accounts.example/people".into(),
            endpoint: "a".repeat(64),
            server_id: "service".into(),
        };
        for (scheme, mapped) in [("https", "http"), ("wss", "ws")] {
            assert_eq!(
                b.map(&format!(
                    "{scheme}://accounts.example/people/api/events?after=23"
                )),
                Some(format!(
                    "{mapped}://{}.iroh:4580/api/events?after=23",
                    b.endpoint
                ))
            );
        }
        for other in [
            "https://accounts.example/peoples/api/events",
            "https://accounts.example/realms/login",
            "https://accounts.example/people/admin",
            "https://other.example/people/api/events",
            "http://accounts.example/people/api/events",
            "https://accounts.example/people@other.example/api",
        ] {
            assert!(b.map(other).is_none());
        }
    }
    #[test]
    fn a_service_whose_iroh_route_stops_returns_to_its_own_address() {
        let bind = |origin: &str, id: &str| {
            ACTIVE.write().unwrap().push(Binding {
                origin: origin.into(),
                endpoint: id.repeat(64),
                server_id: "service".into(),
            })
        };
        // Names no other test uses: the routes are shared by the whole process.
        bind("https://falls-back.example/people", "c");
        bind("https://keeps-iroh.example", "d");
        assert!(mapped("https://falls-back.example/people/api/events").is_some());
        assert!(fall_back("https://falls-back.example/people"));
        assert!(mapped("https://falls-back.example/people/api/events").is_none());
        assert!(!fall_back("https://falls-back.example/people"));
        assert!(mapped("https://keeps-iroh.example/api/events").is_some());
        assert!(fall_back("https://keeps-iroh.example"));
    }
    #[test]
    fn video_keeps_its_public_address_when_a_community_moves_to_iroh() {
        use crate::embedded_network::{private_rtc_origin, routed};
        let origin = "https://moves-to-iroh.example:8443";
        assert_eq!(private_rtc_origin(origin, "service"), None);
        let endpoint = "e".repeat(64);
        iroh_route::open_for_test(&endpoint);
        ACTIVE.write().unwrap().push(Binding {
            origin: origin.into(),
            endpoint: endpoint.clone(),
            server_id: "service".into(),
        });
        // Chat and voice travel through Iroh, but the server's tickets still
        // name its own wss:// address. Asking for a private one refused every
        // camera and screen share there.
        assert!(routed(origin));
        assert_eq!(private_rtc_origin(origin, "service"), None);
        // A community that has only its Iroh address still has to match it.
        let private = format!("http://{endpoint}.iroh:4580");
        assert_eq!(private_rtc_origin(&private, "service"), Some(private));
        assert!(fall_back(origin));
    }
    #[test]
    fn discovery_checks_service_kind_identity_and_route() {
        let mut offer = Offer {
            server_id: "one".into(),
            people: true,
            route: SavedIroh {
                endpoint_id: "b".repeat(64),
                token: "x".repeat(43),
                relay: None,
            },
        };
        assert!(validate(&offer, "one", true).is_ok());
        assert!(validate(&offer, "two", true).is_err());
        assert!(validate(&offer, "one", false).is_err());
        offer.route.endpoint_id.clear();
        assert!(validate(&offer, "one", true).is_err());
    }
}
