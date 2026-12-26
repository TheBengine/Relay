//! Relay's account-free route.
//!
//! A friend is reached by a key instead of an address, so the invitation keeps
//! working when the host's network changes. This crate carries chat (HTTP and
//! WebSocket) and voice (datagrams) between a friend's Relay and a community on
//! the host's PC. Admitted media streams also carry native video and screen sharing
//! to one fixed SFU port; voice keeps its separate datagram path.
//!
//! It runs as its own small program, like `relay-network`, so its dependencies
//! stay out of the main application.
mod calm;
pub mod client;
pub mod control;
pub mod host;
mod media;
pub mod mesh_link;
pub mod path;
mod path_selector;
pub mod policy;
pub mod protocol;
pub mod prepared_route;
pub mod route_proof;
pub mod token;
pub mod turn;

use anyhow::Result;
use iroh::{
    endpoint::{presets, PortmapperConfig},
    Endpoint, RelayMode, SecretKey,
};

/// Where an endpoint finds the other side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Network {
    /// Public relays and n0's address directory. What a real host and friend use.
    Internet,
    /// One loopback address, no relay and no directory. Tests and local checks.
    Loopback,
    /// Only this relay, never a direct path. Tests of a call which has to go
    /// through a relay.
    #[doc(hidden)]
    OnlyRelay(iroh::RelayUrl),
}

/// Binds one endpoint. A friend binds one with a fresh key; a host with its own.
pub(crate) async fn bind(
    network: &Network,
    key: Option<SecretKey>,
    host: bool,
    turn: Option<turn::Turn>,
) -> Result<Endpoint> {
    let alpns = if host {
        vec![protocol::ALPN.to_vec()]
    } else {
        Vec::new()
    };
    bind_all(network, key, alpns, turn).await
}

/// Binds one endpoint that accepts exactly these protocols.
pub(crate) async fn bind_alpns(
    network: &Network,
    key: Option<SecretKey>,
    alpns: Vec<Vec<u8>>,
) -> Result<Endpoint> {
    bind_all(network, key, alpns, None).await
}

async fn bind_all(
    network: &Network,
    key: Option<SecretKey>,
    alpns: Vec<Vec<u8>>,
    turn: Option<turn::Turn>,
) -> Result<Endpoint> {
    let mut builder = match network {
        Network::Internet => Endpoint::builder(presets::N0),
        Network::Loopback => Endpoint::builder(presets::Minimal)
            .clear_address_lookup()
            .portmapper_config(PortmapperConfig::Disabled)
            .clear_ip_transports()
            .relay_mode(RelayMode::Disabled)
            .bind_addr("127.0.0.1:0")?,
        Network::OnlyRelay(url) => Endpoint::builder(presets::Minimal)
            .clear_address_lookup()
            .portmapper_config(PortmapperConfig::Disabled)
            .clear_ip_transports()
            .relay_mode(RelayMode::custom([url.clone()])),
    }
    .path_selector(std::sync::Arc::new(path_selector::AdaptivePaths))
    .alpns(alpns)
    .transport_config(host::transport());
    if let Some(key) = key {
        builder = builder.secret_key(key);
    }
    if let Some(turn) = turn {
        builder = builder.add_custom_transport(std::sync::Arc::new(turn));
    }
    Ok(builder.bind().await?)
}

/// A UDP receive error is about one packet: Windows reports that an earlier one
/// reached a closed port, or that one was too large. The socket still works, so
/// the voice loops go on; ending them would leave a call silent for good. The
/// short pause keeps a socket that does fail every time from using a whole core.
pub(crate) async fn after_udp_error() {
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
}

pub(crate) const VOICE_SEND_BUFFER_BYTES: usize = 12_000;
pub(crate) const VOICE_RECEIVE_BUFFER_BYTES: usize = 64 * 1024;
#[derive(Default)]
pub(crate) struct DatagramDrops {
    total: u64,
    reported: u64,
    last: Option<std::time::Instant>,
}
impl DatagramDrops {
    fn record(&mut self, failed: bool) {
        self.record_at(failed, std::time::Instant::now());
    }
    fn record_at(&mut self, failed: bool, now: std::time::Instant) {
        self.total = self.total.saturating_add(u64::from(failed));
        if self.total > self.reported
            && self.last.is_none_or(|at| {
                now.saturating_duration_since(at) >= std::time::Duration::from_secs(10)
            })
        {
            eprintln!(
                "iroh voice datagram send failures: {} ({} new)",
                self.total,
                self.total - self.reported
            );
            self.reported = self.total;
            self.last = Some(now);
        }
    }
}
#[cfg(test)]
mod voice_buffer_tests {
    #[test]
    fn bounded_transport_and_rate_limited_drop_accounting() {
        // The pinned iroh type exposes its inner limits through Debug, not getters.
        let transport = format!("{:?}", super::host::transport());
        assert!(
            transport.contains("datagram_send_buffer_size: 12000"),
            "{transport}"
        );
        assert!(
            transport.contains("datagram_receive_buffer_size: Some(65536)"),
            "{transport}"
        );
        let now = std::time::Instant::now();
        let mut drops = super::DatagramDrops::default();
        drops.record_at(true, now);
        for _ in 0..100 {
            drops.record_at(true, now + std::time::Duration::from_secs(1));
        }
        assert_eq!((drops.total, drops.reported), (101, 1));
        drops.record_at(false, now + std::time::Duration::from_secs(10));
        assert_eq!(drops.reported, 101);
    }
}
