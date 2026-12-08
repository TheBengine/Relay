//! Fallback name lookup for the public Relay account service.
//!
//! The account service is published through Tailscale Funnel. On a PC that also
//! runs Tailscale, Windows can keep a stale MagicDNS/hosts answer that maps the
//! public name to the server's tailnet address (100.64.0.0/10). While this PC is
//! offline on the tailnet that address cannot be reached, so sign-in failed with
//! "Cannot reach the Relay account service" even though the service was up.
//!
//! Only when a connection fails AND the system resolver returned nothing but
//! tailnet addresses, the name is looked up once over DNS-over-HTTPS and the
//! request is retried against those public addresses. The answer only chooses an
//! IP address: TLS still verifies the account service's certificate for its own
//! name, so a wrong answer cannot impersonate the service.
use std::{
    io::Read,
    net::{IpAddr, SocketAddr, ToSocketAddrs},
    sync::Mutex,
    time::{Duration, Instant},
};
use url::Url;

/// Public resolvers reached by IP address, so they do not depend on the broken
/// system lookup. Both certificates cover the IP address itself.
const RESOLVERS: [&str; 2] = ["https://1.1.1.1/dns-query", "https://8.8.8.8/resolve"];
const ANSWER_LIMIT: u64 = 64 * 1024;
const CACHE_FOR: Duration = Duration::from_secs(10 * 60);

static CACHE: Mutex<Option<(String, Vec<SocketAddr>, Instant)>> = Mutex::new(None);

/// Tailscale's IPv4 range (100.64.0.0/10) and IPv6 ULA prefix (fd7a:115c:a1e0::/48).
pub(crate) fn tailnet_address(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let octets = v4.octets();
            octets[0] == 100 && (octets[1] & 0xc0) == 64
        }
        IpAddr::V6(v6) => {
            let segments = v6.segments();
            segments[0] == 0xfd7a && segments[1] == 0x115c && segments[2] == 0xa1e0
        }
    }
}

/// An address a public HTTPS service can really have.
fn public_address(ip: IpAddr) -> bool {
    if ip.is_unspecified() || ip.is_loopback() || ip.is_multicast() || tailnet_address(ip) {
        return false;
    }
    match ip {
        IpAddr::V4(v4) => !(v4.is_private() || v4.is_link_local() || v4.is_broadcast()),
        IpAddr::V6(v6) => {
            let first = v6.segments()[0];
            // Unique local (fc00::/7) and link-local (fe80::/10).
            (first & 0xfe00) != 0xfc00 && (first & 0xffc0) != 0xfe80
        }
    }
}

/// True when the system resolver answers, and every answer is a tailnet address.
fn system_answer_is_only_tailnet(host: &str, port: u16) -> bool {
    match (host, port).to_socket_addrs() {
        Ok(addresses) => {
            let addresses: Vec<_> = addresses.collect();
            !addresses.is_empty() && addresses.iter().all(|address| tailnet_address(address.ip()))
        }
        Err(_) => false,
    }
}

/// Reads the A/AAAA records out of a JSON DNS answer (Cloudflare and Google use
/// the same format). Anything that is not a public address is dropped.
pub(crate) fn parse_answer(json: &[u8], port: u16) -> Vec<SocketAddr> {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(json) else {
        return Vec::new();
    };
    if value["Status"].as_u64() != Some(0) {
        return Vec::new();
    }
    value["Answer"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|record| matches!(record["type"].as_u64(), Some(1 | 28)))
        .filter_map(|record| record["data"].as_str()?.parse::<IpAddr>().ok())
        .filter(|ip| public_address(*ip))
        .map(|ip| SocketAddr::new(ip, port))
        .collect()
}

fn lookup_over_https(host: &str, port: u16) -> Vec<SocketAddr> {
    let Ok(client) = reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(5))
        .build()
    else {
        return Vec::new();
    };
    for resolver in RESOLVERS {
        let mut found = Vec::new();
        for record_type in ["A", "AAAA"] {
            let Ok(url) = Url::parse_with_params(resolver, &[("name", host), ("type", record_type)])
            else {
                continue;
            };
            let Ok(response) = client
                .get(url)
                .header(reqwest::header::ACCEPT, "application/dns-json")
                .send()
            else {
                continue;
            };
            if !response.status().is_success() {
                continue;
            }
            let mut bytes = Vec::new();
            if response.take(ANSWER_LIMIT + 1).read_to_end(&mut bytes).is_err()
                || bytes.len() as u64 > ANSWER_LIMIT
            {
                continue;
            }
            found.extend(parse_answer(&bytes, port));
        }
        if !found.is_empty() {
            return found;
        }
    }
    Vec::new()
}

/// A client pinned to the public addresses of `url`'s host, or `None` when the
/// failure was not caused by a tailnet-only system answer (or no public address
/// could be found). `build` must apply the same settings as the normal client.
pub(crate) fn retry_client(
    url: &Url,
    build: impl FnOnce(reqwest::blocking::ClientBuilder) -> reqwest::blocking::ClientBuilder,
) -> Option<reqwest::blocking::Client> {
    let host = url.domain()?;
    let port = url.port_or_known_default()?;
    if !system_answer_is_only_tailnet(host, port) {
        return None;
    }
    let cached = CACHE
        .lock()
        .ok()
        .and_then(|cache| cache.clone())
        .filter(|(name, _, at)| name == host && at.elapsed() < CACHE_FOR)
        .map(|(_, addresses, _)| addresses);
    let addresses = match cached {
        Some(addresses) => addresses,
        None => {
            let addresses = lookup_over_https(host, port);
            if addresses.is_empty() {
                return None;
            }
            if let Ok(mut cache) = CACHE.lock() {
                *cache = Some((host.to_owned(), addresses.clone(), Instant::now()));
            }
            addresses
        }
    };
    build(reqwest::blocking::Client::builder())
        .resolve_to_addrs(host, &addresses)
        .build()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_tailnet_addresses() {
        assert!(tailnet_address("100.85.18.105".parse().unwrap()));
        assert!(tailnet_address("100.64.0.1".parse().unwrap()));
        assert!(tailnet_address("100.127.255.254".parse().unwrap()));
        assert!(!tailnet_address("100.128.0.1".parse().unwrap()));
        assert!(!tailnet_address("100.63.255.255".parse().unwrap()));
        assert!(!tailnet_address("185.40.234.37".parse().unwrap()));
        assert!(tailnet_address("fd7a:115c:a1e0::1".parse().unwrap()));
        assert!(!tailnet_address("2a00:dd80:20::274".parse().unwrap()));
    }

    #[test]
    fn keeps_only_public_records_from_a_dns_answer() {
        let answer = br#"{"Status":0,"Answer":[
            {"name":"relay-accounts.example.","type":5,"data":"other.example."},
            {"name":"relay-accounts.example.","type":1,"data":"185.40.234.37"},
            {"name":"relay-accounts.example.","type":1,"data":"100.85.18.105"},
            {"name":"relay-accounts.example.","type":1,"data":"192.168.1.10"},
            {"name":"relay-accounts.example.","type":28,"data":"2a00:dd80:20::274"},
            {"name":"relay-accounts.example.","type":28,"data":"fd7a:115c:a1e0::5"},
            {"name":"relay-accounts.example.","type":16,"data":"\"1.2.3.4\""}
        ]}"#;
        let found = parse_answer(answer, 443);
        assert_eq!(
            found,
            vec![
                "185.40.234.37:443".parse().unwrap(),
                "[2a00:dd80:20::274]:443".parse().unwrap(),
            ]
        );
    }

    #[test]
    fn ignores_failed_or_malformed_answers() {
        assert!(parse_answer(br#"{"Status":3,"Answer":[{"type":1,"data":"1.1.1.1"}]}"#, 443).is_empty());
        assert!(parse_answer(b"not json", 443).is_empty());
        assert!(parse_answer(br#"{"Status":0}"#, 443).is_empty());
    }

    #[test]
    fn leaves_ip_hosts_and_normal_answers_alone() {
        let ip = Url::parse("https://185.40.234.37/realms/x").unwrap();
        assert!(retry_client(&ip, |builder| builder).is_none());
        let local = Url::parse("https://localhost/realms/x").unwrap();
        assert!(retry_client(&local, |builder| builder).is_none());
    }
}
