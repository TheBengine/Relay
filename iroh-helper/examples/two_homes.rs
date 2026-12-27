//! A host and a friend in two different homes, for scripts/test-two-homes.py.
//! Offline acceptance driver, never included in the distributed helper.
//!
//! The same iroh and the same transport settings as the helper, against a relay
//! of our own. The script puts each of the three in its own network.
//!
//!     two_homes relay ADDRESS [BYTES_PER_SECOND]
//!     two_homes host ADDRESS [TURN_SERVER [MOST_BYTES]]    name and password from TURN_USERNAME and TURN_PASSWORD, or the test's;
//!                                                          TURN_NEXT="SERVER SECONDS" changes to another one
//!     two_homes friend ADDRESS SECONDS      one line of JSON at the end
use anyhow::Result;
use bytes::Bytes;
use iroh::{endpoint::presets, tls::CaTlsConfig, Endpoint, EndpointAddr, RelayMode, SecretKey, TransportAddr};
use std::{
    net::Ipv4Addr,
    num::NonZeroU32,
    time::{Duration, Instant},
};

use relay_iroh::turn::{Server, Turn};

const ALPN: &[u8] = b"relay-two-homes";
/// What Relay sends of one voice: 50 packets a second, about 96 kbit/s.
const EVERY: Duration = Duration::from_millis(20);
/// How long pictures are asked for at the end.
const PICTURES: Duration = Duration::from_secs(4);
const VOICE_BYTES: usize = 240;

fn secret(name: &str, usual: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| usual.into())
}

fn key(number: u8) -> SecretKey {
    SecretKey::from_bytes(&[number; 32])
}

async fn endpoint(url: &iroh::RelayUrl, number: u8, turn: Option<Turn>) -> Result<Endpoint> {
    let mut builder = Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Custom([iroh_relay::RelayConfig::from(url.clone())].into_iter().collect()))
        .ca_tls_config(CaTlsConfig::insecure_skip_verify())
        .alpns(vec![ALPN.to_vec()])
        .transport_config(relay_iroh::host::transport())
        .secret_key(key(number));
    if let Some(turn) = turn {
        builder = builder.add_custom_transport(std::sync::Arc::new(turn));
    }
    Ok(builder.bind().await?)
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
            let turn = args.get(2).map(|address| {
                let turn = Turn::default();
                turn.set_server(Some(Server { address: address.clone(), username: secret("TURN_USERNAME", "relay"), password: secret("TURN_PASSWORD", "homes"), valid_secs: 3600, most_bytes: args.get(3).map_or(u64::MAX / 4, |most| most.parse().unwrap()) }));
                turn
            });
            let endpoint = endpoint(&url, 1, turn.clone()).await?;
            if let Some(turn) = turn.clone() {
                tokio::spawn(turn.run(endpoint.clone()));
            }
            if let (Some(turn), Ok(next)) = (turn.clone(), std::env::var("TURN_NEXT")) {
                let (address, after) = next.split_once(' ').unwrap();
                let (address, after) = (address.to_owned(), Duration::from_secs(after.parse()?));
                tokio::spawn(async move {
                    while turn.station().is_none() {
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                    tokio::time::sleep(after).await;
                    turn.set_server(Some(Server { address: address.clone(), username: "relay".into(), password: "homes".into(), valid_secs: 3600, most_bytes: u64::MAX / 4 }));
                    loop {
                        tokio::time::sleep(Duration::from_millis(100)).await;
                        if turn.station().as_ref() == Some(&address) {
                            println!("changed");
                            break;
                        }
                    }
                });
            }
            endpoint.online().await;
            println!("ready");
            while let Some(incoming) = endpoint.accept().await {
                let turn = turn.clone();
                tokio::spawn(async move {
                    let Ok(connection) = incoming.await else { return };
                    if let Some(turn) = turn {
                        tokio::spawn(relay_iroh::turn::watch(connection.clone(), turn));
                    }
                    // Pictures, as fast as they go, for whoever asks.
                    let pictures = connection.clone();
                    tokio::spawn(async move {
                        while let Ok((mut send, _receive)) = pictures.accept_bi().await {
                            let piece = vec![7u8; 16 * 1024];
                            while send.write_all(&piece).await.is_ok() {}
                        }
                    });
                    // Everything the friend says comes straight back.
                    while let Ok(packet) = connection.read_datagram().await {
                        let _ = connection.send_datagram(packet);
                    }
                });
            }
        }
        "friend" => {
            let seconds = Duration::from_secs(args[2].parse()?);
            let endpoint = endpoint(&url, 2, None).await?;
            let start = Instant::now();
            let host = EndpointAddr::from_parts(key(1).public(), [TransportAddr::Relay(url)]);
            let connection = endpoint.connect(host, ALPN).await?;
            let connected = start.elapsed();
            let borrowed = relay_iroh::path::Borrowed::default();
            tokio::spawn(borrowed.clone().listen(connection.clone()));
            let (mut sent, mut direct, mut delays) = (0usize, None, Vec::new());
            let (mut silence, mut heard) = (Duration::ZERO, None::<Instant>);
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
                        silence = silence.max(heard.replace(Instant::now()).map_or(Duration::ZERO, |last| last.elapsed()));
                        delays.push((start.elapsed().as_micros() as u64 - then) as f64 / 1000.0);
                    }
                }
            }
            silence = silence.max(heard.map_or(Duration::ZERO, |last| last.elapsed()));
            // How much the host gets through to the friend.
            let (mut ask, mut pictures) = connection.open_bi().await?;
            ask.write_all(b"go").await?;
            let (mut got, mut piece, mut from) = (0usize, vec![0u8; 64 * 1024], None);
            let end = tokio::time::Instant::now() + PICTURES;
            let asked = Instant::now();
            let mut pause = Duration::ZERO;
            let mut last_piece = asked;
            while let Ok(Ok(Some(size))) = tokio::time::timeout_at(end, pictures.read(&mut piece)).await {
                from.get_or_insert_with(Instant::now);
                got += size;
                pause = pause.max(last_piece.elapsed());
                last_piece = Instant::now();
            }
            pause = pause.max(last_piece.elapsed());
            // After the pictures: is somebody there, and which way?
            let relayed = connection.paths().iter().any(|path| path.is_selected() && path.is_relay());
            let kbit = from.map(|from| got as f64 * 8.0 / 1000.0 / from.elapsed().as_secs_f64());
            // The last two seconds, when the path has settled.
            let mut last = delays[delays.len().saturating_sub(100)..].to_vec();
            last.sort_by(f64::total_cmp);
            println!(
                "{}",
                serde_json::json!({
                    "connected_s": connected.as_secs_f64(),
                    // What Relay's window says about it.
                    "shown": relay_iroh::path::of(&connection, &borrowed).kind,
                    "direct_s": direct.map(|at| at.as_secs_f64()),
                    "sent": sent,
                    "came_back": delays.len(),
                    "longest_silence_s": silence.as_secs_f64(),
                    "pictures_kbit": kbit,
                    "pictures_pause_s": pause.as_secs_f64(),
                    "ends_on_relay": relayed,
                    "round_trip_ms": last.get(last.len() / 2),
                })
            );
            endpoint.close().await;
        }
        _ => anyhow::bail!("relay, host or friend"),
    }
    Ok(())
}
