//! A host and a friend in two different homes, for scripts/test-two-homes.py.
//! Offline acceptance driver, never included in the distributed helper.
//!
//! The same iroh and the same transport settings as the helper, against a relay
//! of our own. The script puts each of the three in its own network.
//!
//!     two_homes relay ADDRESS [BYTES_PER_SECOND]
//!     two_homes host ADDRESS
//!     two_homes friend ADDRESS SECONDS      one line of JSON at the end
use anyhow::Result;
use bytes::Bytes;
use iroh::{endpoint::presets, tls::CaTlsConfig, Endpoint, EndpointAddr, RelayMode, SecretKey, TransportAddr};
use std::{
    net::Ipv4Addr,
    num::NonZeroU32,
    time::{Duration, Instant},
};

const ALPN: &[u8] = b"relay-two-homes";
/// What Relay sends of one voice: 50 packets a second, about 96 kbit/s.
const EVERY: Duration = Duration::from_millis(20);
const VOICE_BYTES: usize = 240;

fn key(number: u8) -> SecretKey {
    SecretKey::from_bytes(&[number; 32])
}

async fn endpoint(url: &iroh::RelayUrl, number: u8) -> Result<Endpoint> {
    Ok(Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Custom([iroh_relay::RelayConfig::from(url.clone())].into_iter().collect()))
        .ca_tls_config(CaTlsConfig::insecure_skip_verify())
        .alpns(vec![ALPN.to_vec()])
        .transport_config(relay_iroh::host::transport())
        .secret_key(key(number))
        .bind()
        .await?)
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (role, address) = (args[0].as_str(), args[1].parse::<Ipv4Addr>()?);
    let url: iroh::RelayUrl = format!("https://{address}").parse()?;
    match role {
        "relay" => {
            let mut config = iroh_relay::server::testing::server_config();
            let relay = config.relay.as_mut().unwrap();
            relay.http_bind_addr = (address, 80).into();
            relay.tls.as_mut().unwrap().https_bind_addr = (address, 443).into();
            if let Some(rate) = args.get(2) {
                // As iroh's public relays: it reads slower and loses nothing.
                let rate = rate.parse::<NonZeroU32>()?;
                let mut limit = iroh_relay::server::ClientRateLimit::new(rate);
                limit.max_burst_bytes = NonZeroU32::new(rate.get() / 2);
                relay.limits.client_rx = Some(limit);
            }
            config.quic.as_mut().unwrap().bind_addr = (address, 7842).into();
            let _server = iroh_relay::server::Server::spawn(config).await?;
            println!("ready");
            std::future::pending::<()>().await;
        }
        "host" => {
            let endpoint = endpoint(&url, 1).await?;
            endpoint.online().await;
            println!("ready");
            while let Some(incoming) = endpoint.accept().await {
                tokio::spawn(async move {
                    let Ok(connection) = incoming.await else { return };
                    // Everything the friend says comes straight back.
                    while let Ok(packet) = connection.read_datagram().await {
                        let _ = connection.send_datagram(packet);
                    }
                });
            }
        }
        "friend" => {
            let seconds = Duration::from_secs(args[2].parse()?);
            let endpoint = endpoint(&url, 2).await?;
            let start = Instant::now();
            let host = EndpointAddr::from_parts(key(1).public(), [TransportAddr::Relay(url)]);
            let connection = endpoint.connect(host, ALPN).await?;
            let connected = start.elapsed();
            let (mut sent, mut direct, mut delays) = (0usize, None, Vec::new());
            let mut tick = tokio::time::interval(EVERY);
            let end = Instant::now() + seconds;
            while Instant::now() < end {
                tokio::select! {
                    _ = tick.tick() => {
                        let mut packet = vec![0u8; VOICE_BYTES];
                        packet[..8].copy_from_slice(&(start.elapsed().as_micros() as u64).to_le_bytes());
                        connection.send_datagram(Bytes::from(packet))?;
                        sent += 1;
                        if direct.is_none() && connection.paths().iter().any(|path| path.is_ip()) {
                            direct = Some(start.elapsed());
                        }
                    }
                    packet = connection.read_datagram() => {
                        let then = u64::from_le_bytes(packet?[..8].try_into()?);
                        delays.push((start.elapsed().as_micros() as u64 - then) as f64 / 1000.0);
                    }
                }
            }
            // The last two seconds, when the path has settled.
            let mut last = delays[delays.len().saturating_sub(100)..].to_vec();
            last.sort_by(f64::total_cmp);
            println!(
                "{}",
                serde_json::json!({
                    "connected_s": connected.as_secs_f64(),
                    // What Relay's window says about it.
                    "shown": relay_iroh::path::of(&connection).kind,
                    "direct_s": direct.map(|at| at.as_secs_f64()),
                    "sent": sent,
                    "came_back": delays.len(),
                    "round_trip_ms": last.get(last.len() / 2),
                })
            );
            endpoint.close().await;
        }
        _ => anyhow::bail!("relay, host or friend"),
    }
    Ok(())
}
