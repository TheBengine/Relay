//! Choose between live paths to the same authenticated Iroh endpoint.
//! Discovery, connectivity checks and QUIC migration remain Iroh's responsibility.
use iroh::endpoint::transports::{AddrKind, PathSelection, PathSelectionContext, PathSelector};
use std::time::Duration;

#[derive(Debug)]
pub(crate) struct AdaptivePaths;

// Scores are equivalent round-trip delays, not measurements for display.
// Prefer direct transport on similar links. Only count loss after enough
// traffic, and cap its effect on sparse or heavily congested paths.
fn recent(sent: u64, lost: u64, baseline: Option<(u64, u64)>) -> (u64, u64) {
    match baseline {
        Some((old_sent, old_lost)) if old_sent <= sent && old_lost <= lost => {
            (sent - old_sent, lost - old_lost)
        }
        _ => (sent, lost),
    }
}

fn cost(rtt: Duration, relay: bool, sent: u64, lost: u64) -> Duration {
    let delay = if rtt.is_zero() {
        Duration::from_secs(60)
    } else {
        rtt
    };
    let loss_ms = if sent >= 64 && lost >= 2 {
        (lost.saturating_mul(1000) / sent).min(100)
    } else {
        0
    };
    delay.saturating_add(Duration::from_millis(loss_ms + if relay { 15 } else { 0 }))
}

// Keep a working path through jitter, but never hold onto a missing path.
fn switch(current: Option<Duration>, best: Duration) -> bool {
    current.is_none_or(|old| {
        let margin = (old / 10).clamp(Duration::from_millis(5), Duration::from_millis(25));
        old.saturating_sub(best) >= margin
    })
}

impl PathSelector for AdaptivePaths {
    fn select(&self, ctx: &PathSelectionContext<'_>) -> PathSelection {
        choose(ctx, |kind, rtt, sent, lost| {
            cost(rtt, kind == AddrKind::Relay, sent, lost)
        })
    }
}
fn choose(
    ctx: &PathSelectionContext<'_>,
    score_for: impl Fn(AddrKind, Duration, u64, u64) -> Duration,
) -> PathSelection {
    let mut current = None;
    let mut best = None;
    let mut selection = PathSelection::none();
    for path in ctx.paths() {
        let Some(stats) = path.stats() else { continue };
        let addr = path.network_path();
        let (sent, lost) = recent(stats.udp_tx.datagrams, stats.lost_packets, path.baseline);
        let score = score_for(addr.addr_kind(), stats.rtt, sent, lost);
        // Several connections can use the same path. Compare the best
        // observation for each, including the current path.
        if Some(addr) == ctx.current() {
            current = Some(current.map_or(score, |old: Duration| old.min(score)));
        }
        if best.as_ref().is_none_or(|(_, old)| score < *old) {
            best = Some((path, score));
        }
    }
    if let Some((path, score)) = best {
        if switch(current, score) {
            selection.set(&path);
        }
    }
    selection
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    #[test]
    fn direct_wins_close_calls_but_a_faster_relay_can_take_over() {
        let relay = cost(ms(30), true, 200, 0);
        assert!(switch(Some(relay), cost(ms(35), false, 200, 0)));
        assert!(switch(Some(cost(ms(100), false, 200, 0)), relay));
        assert!(!switch(Some(cost(ms(40), false, 200, 0)), relay));
    }

    #[test]
    fn no_flapping_and_no_delay_when_current_path_disappears() {
        assert!(!switch(Some(ms(30)), ms(26)));
        assert!(!switch(Some(ms(150)), ms(141)));
        assert!(switch(Some(ms(150)), ms(130)));
        assert!(switch(None, ms(350)));
        assert!(cost(Duration::ZERO, false, 0, 0) > cost(ms(80), true, 100, 0));
    }

    #[test]
    fn long_call_detects_new_loss_and_returns_to_direct_after_recovery() {
        let relay = cost(ms(35), true, 600, 0);
        let direct = |sent, lost, baseline| {
            let (sent, lost) = recent(sent, lost, Some(baseline));
            cost(ms(20), false, sent, lost)
        };
        let degraded = direct(500_600, 48, (500_000, 0));
        assert!(switch(Some(degraded), relay));
        let recovered = direct(501_200, 48, (500_600, 48));
        assert!(switch(Some(relay), recovered));
        assert_eq!(recent(20, 1, Some((500_600, 48))), (20, 1));
    }

    #[test]
    fn loss_can_outweigh_latency_but_a_single_drop_cannot() {
        let relay = cost(ms(40), true, 120, 0);
        assert!(switch(Some(cost(ms(20), false, 200, 12)), relay));
        assert_eq!(cost(ms(20), false, 64, 1), ms(20));
        assert_eq!(cost(ms(20), false, 10, 2), ms(20));
        assert_eq!(cost(ms(20), false, 100, 99), ms(120));
    }

    // The local UDP path and the in-memory stand-in for a relay are both
    // real QUIC paths. Only their latency inputs are scripted.
    #[derive(Debug)]
    struct Script(std::sync::atomic::AtomicU64);

    impl PathSelector for Script {
        fn select(&self, ctx: &PathSelectionContext<'_>) -> PathSelection {
            choose(ctx, |kind, _, _, _| match kind {
                AddrKind::Custom(_) => cost(ms(25), true, 0, 0),
                _ => ms(self.0.load(std::sync::atomic::Ordering::Relaxed)),
            })
        }
    }

    #[tokio::test]
    async fn live_datagrams_survive_switch_and_return_on_the_same_connection() {
        use iroh::{
            endpoint::{presets, PortmapperConfig},
            relay_test_transport::{to_custom_addr, TestNetwork},
            Endpoint, EndpointAddr, RelayMode, SecretKey, TransportAddr,
        };
        use std::sync::{
            atomic::{AtomicU64, Ordering},
            Arc,
        };
        use tokio::time::timeout;
        let network = TestNetwork::new();
        let script = Arc::new(Script(AtomicU64::new(12)));
        let bind = || {
            let key = SecretKey::generate();
            let transport = network.create_transport(key.public()).unwrap();
            Endpoint::builder(presets::Minimal)
                .clear_address_lookup()
                .clear_ip_transports()
                .portmapper_config(PortmapperConfig::Disabled)
                .relay_mode(RelayMode::Disabled)
                .bind_addr("127.0.0.1:0")
                .unwrap()
                .add_custom_transport(transport)
                .secret_key(key)
                .alpns(vec![crate::protocol::ALPN.to_vec()])
                .transport_config(crate::host::transport())
                .path_selector(script.clone())
                .bind()
        };
        let a = bind().await.unwrap();
        let b = bind().await.unwrap();
        let dest = EndpointAddr::from_parts(
            b.id(),
            b.addr()
                .addrs
                .into_iter()
                .chain([TransportAddr::Custom(to_custom_addr(b.id()))]),
        );
        let (client, server) = timeout(Duration::from_secs(8), async {
            tokio::join!(a.connect(dest, crate::protocol::ALPN), async {
                b.accept().await.unwrap().await.unwrap()
            })
        })
        .await
        .unwrap();
        let client = client.unwrap();
        let id = client.stable_id();
        let peer_id = server.stable_id();
        let mut seq = 0u32;
        let mut max_delay = Duration::ZERO;
        let mut pace = tokio::time::interval(ms(20));
        pace.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        // Keep sending in both directions. A 2 ms improvement must not switch paths.
        for (latency, want_ip) in [(12, true), (42, true), (120, false), (12, true)] {
            script.0.store(latency, Ordering::Relaxed);
            let mut settled = false;
            for _ in 0..210 {
                pace.tick().await;
                seq += 1;
                let start = tokio::time::Instant::now();
                let mut frame = [0u8; 120];
                frame[..4].copy_from_slice(&seq.to_le_bytes());
                let up = bytes::Bytes::copy_from_slice(&frame);
                frame[4] = 1;
                let down = bytes::Bytes::copy_from_slice(&frame);
                client.send_datagram(up.clone()).unwrap();
                server.send_datagram(down.clone()).unwrap();
                let (rx_up, rx_down) = timeout(ms(250), async {
                    tokio::join!(server.read_datagram(), client.read_datagram())
                })
                .await
                .expect("datagram gap during migration");
                max_delay = max_delay.max(start.elapsed());
                assert_eq!(rx_up.unwrap(), up);
                assert_eq!(rx_down.unwrap(), down);
                assert_eq!((client.stable_id(), server.stable_id()), (id, peer_id));
                let selected = [&client, &server].map(|conn| {
                    let paths = conn.paths();
                    if paths.iter().count() < 2 {
                        return None;
                    }
                    let active = paths.iter().find(|p| p.is_selected()).map(|p| p.is_ip());
                    active
                });
                if latency == 42 {
                    assert_eq!(selected, [Some(true); 2]);
                }
                if selected == [Some(want_ip); 2] {
                    settled = true;
                    if latency != 42 {
                        break;
                    }
                }
            }
            assert!(
                settled,
                "failed to select IP={want_ip} with direct RTT {latency}ms"
            );
        }
        eprintln!("{seq} datagrams each way, max local delivery delay {max_delay:?}");
        client.close(0u32.into(), b"done");
        tokio::join!(a.close(), b.close());
    }
}
