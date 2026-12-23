//! A friend whose way to the server is a slow iroh relay, for
//! scripts/test-rtc-linux.py --friend-behind-relay.
//! Offline acceptance driver, never included in the distributed helper.
//!
//! Both ends are the helper's own code. The relay reads a limited number of
//! bytes a second and loses nothing, as iroh's public relays do, so whatever is
//! sent too much waits in a queue somewhere on the way. Voice-sized packets run
//! beside the call all the time, and their delay is printed every five seconds.
//!
//! Settings come from the environment: LIMIT (bytes a second), SFU_PORT (the
//! video server, on 127.0.0.1; it says it is at 127.0.0.9, which is here),
//! PEER_PORT and INGRESS (the community server's entrance for friends), ROUTE (a
//! file for the friend's address) and SLOW_NOW (once this file is there, new
//! video connections go through the relay; those from before go straight).
use anyhow::{Context, Result};
use relay_iroh::{
    client::{Client, RouteSpec},
    host::{HostConfig, HostService},
    token, Network,
};
use std::{
    collections::HashMap,
    net::SocketAddr,
    num::NonZeroU32,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream, UdpSocket},
    sync::mpsc,
    time::sleep_until,
};

/// Bytes on their way over a long line. What waits here is bounded like a
/// network's own buffer, so a relay that stops reading is still felt.
const ONE_WAY: Duration = Duration::from_millis(10);
const LINE_HOLDS: usize = 64 * 1024;

async fn one_way(mut from: tokio::net::tcp::OwnedReadHalf, mut to: tokio::net::tcp::OwnedWriteHalf) {
    let room = Arc::new(tokio::sync::Semaphore::new(LINE_HOLDS));
    let (tx, mut rx) = mpsc::unbounded_channel::<(tokio::time::Instant, Vec<u8>)>();
    let free = room.clone();
    tokio::spawn(async move {
        while let Some((due, bytes)) = rx.recv().await {
            sleep_until(due).await;
            if to.write_all(&bytes).await.is_err() {
                return;
            }
            free.add_permits(bytes.len());
        }
    });
    let mut buffer = vec![0u8; 16 * 1024];
    while let Ok(n @ 1..) = from.read(&mut buffer).await {
        let Ok(taken) = room.acquire_many(n as u32).await else { return };
        taken.forget();
        if tx.send((tokio::time::Instant::now() + ONE_WAY, buffer[..n].to_vec())).is_err() {
            return;
        }
    }
}

/// A relay behind a line of 10 ms each way. Returns the address both ends use.
async fn relay(bytes_per_second: NonZeroU32) -> Result<(iroh_relay::server::Server, iroh::RelayUrl)> {
    use iroh_relay::server::{ClientRateLimit, RelayConfig, Server, ServerConfig};
    let mut relay = RelayConfig::new(([127, 0, 0, 1], 0));
    let mut limit = ClientRateLimit::new(bytes_per_second);
    limit.max_burst_bytes = NonZeroU32::new(bytes_per_second.get() / 2);
    relay.limits.client_rx = Some(limit);
    let mut config = ServerConfig::default();
    config.relay = Some(relay);
    let server = Server::spawn(config).await?;
    let real = server.http_addr().context("the relay has no address")?;
    let line = TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}", line.local_addr()?).parse()?;
    tokio::spawn(async move {
        while let Ok((near, _)) = line.accept().await {
            let Ok(far) = TcpStream::connect(real).await else { continue };
            let _ = (near.set_nodelay(true), far.set_nodelay(true));
            let ((a, b), (c, d)) = (near.into_split(), far.into_split());
            tokio::spawn(one_way(a, d));
            tokio::spawn(one_way(c, b));
        }
    });
    Ok((server, url))
}

/// The packets of one ICE socket, straight to the video server and back.
async fn straight(view: Arc<UdpSocket>, at: SocketAddr, sfu: u16, mut packets: mpsc::UnboundedReceiver<Vec<u8>>) -> Result<()> {
    let udp = UdpSocket::bind("127.0.0.1:0").await?;
    udp.connect(("127.0.0.1", sfu)).await?;
    let mut buffer = [0u8; 2048];
    loop {
        tokio::select! {
            packet = packets.recv() => {
                let Some(packet) = packet else { return Ok(()) };
                udp.send(&packet).await?;
            }
            read = udp.recv(&mut buffer) => {
                view.send_to(&buffer[..read?], at).await?;
            }
        }
    }
}

/// The same through the friend's helper, as the app sends them.
async fn through_helper(view: Arc<UdpSocket>, at: SocketAddr, http: SocketAddr, mut packets: mpsc::UnboundedReceiver<Vec<u8>>) -> Result<()> {
    let mut tunnel = TcpStream::connect(http).await?;
    tunnel.set_nodelay(true)?;
    tunnel
        .write_all(b"POST /_relay/media HTTP/1.1\r\nHost: relay\r\nConnection: upgrade\r\nUpgrade: relay-media-v1\r\nContent-Length: 0\r\n\r\n")
        .await?;
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(tunnel.read_u8().await?);
    }
    anyhow::ensure!(head.starts_with(b"HTTP/1.1 101"), "{}", String::from_utf8_lossy(&head));
    let (mut from, mut to) = tunnel.into_split();
    let back = async move {
        loop {
            let mut packet = vec![0; from.read_u16().await?.into()];
            from.read_exact(&mut packet).await?;
            view.send_to(&packet, at).await?;
        }
        #[allow(unreachable_code)]
        anyhow::Ok(())
    };
    let forth = async move {
        while let Some(packet) = packets.recv().await {
            to.write_all(&[&(packet.len() as u16).to_be_bytes(), &packet[..]].concat()).await?;
        }
        anyhow::Ok(())
    };
    tokio::try_join!(back, forth)?;
    Ok(())
}

async fn video(view: Arc<UdpSocket>, http: SocketAddr, sfu: u16, slow_now: PathBuf) -> Result<()> {
    let mut ways: HashMap<SocketAddr, mpsc::UnboundedSender<Vec<u8>>> = HashMap::new();
    let mut buffer = [0u8; 2048];
    loop {
        let (n, at) = view.recv_from(&mut buffer).await?;
        let way = ways.entry(at).or_insert_with(|| {
            let (tx, rx) = mpsc::unbounded_channel();
            let (view, slow) = (view.clone(), slow_now.exists());
            println!("video of {at} goes {}", if slow { "through the relay" } else { "straight" });
            tokio::spawn(async move {
                let end = if slow { through_helper(view, at, http, rx).await } else { straight(view, at, sfu, rx).await };
                println!("video of {at} ended: {end:?}");
            });
            tx
        });
        let _ = way.send(buffer[..n].to_vec());
    }
}

fn setting(name: &str) -> Result<String> {
    std::env::var(name).with_context(|| format!("{name} is missing"))
}

#[tokio::main]
async fn main() -> Result<()> {
    let sfu: u16 = setting("SFU_PORT")?.parse()?;
    let (_relay, url) = relay(setting("LIMIT")?.parse()?).await?;
    let network = Network::OnlyRelay(url.clone());
    let voice = UdpSocket::bind("127.0.0.1:0").await?;
    let token = token::new_token()?;
    let host = HostService::start(HostConfig {
        secret_key: iroh::SecretKey::from_bytes(&token::random_bytes::<32>()?),
        token: token.clone(),
        peer_port: setting("PEER_PORT")?.parse()?,
        ingress_token: setting("INGRESS")?,
        udp_port: voice.local_addr()?.port(),
        media_udp_port: sfu,
        network: network.clone(),
    })
    .await?;
    anyhow::ensure!(host.wait_online(Duration::from_secs(10)).await, "the host did not reach the relay");
    let client = Client::new(network).await?;
    let spec = RouteSpec { id: host.endpoint_id(), relay: Some(url), token, direct: Vec::new() };
    let route = client.route(spec).await?;
    let view = Arc::new(UdpSocket::bind(("127.0.0.9", sfu)).await?);
    tokio::spawn(video(view, route.http, sfu, setting("SLOW_NOW")?.into()));

    let friend = UdpSocket::bind("127.0.0.1:0").await?;
    friend.connect(("127.0.0.1", route.voice_udp_port)).await?;
    friend.send(b"hello").await?;
    let mut buffer = [0u8; 2048];
    let (_, friend_at) = voice.recv_from(&mut buffer).await?;
    let start = Instant::now();
    let delays: Arc<Mutex<Vec<f64>>> = Arc::default();
    let heard = delays.clone();
    tokio::spawn(async move {
        let mut packet = [0u8; 2048];
        while friend.recv(&mut packet).await.is_ok() {
            let sent = u64::from_le_bytes(packet[..8].try_into().unwrap());
            heard.lock().unwrap().push((start.elapsed().as_micros() as u64 - sent) as f64 / 1000.0);
        }
    });
    std::fs::write(setting("ROUTE")?, format!("http://{}", route.http))?;
    println!("READY");
    let (mut tick, mut sent) = (tokio::time::interval(Duration::from_millis(20)), 0);
    loop {
        tick.tick().await;
        let mut packet = [0u8; 120];
        packet[..8].copy_from_slice(&(start.elapsed().as_micros() as u64).to_le_bytes());
        voice.send_to(&packet, friend_at).await?;
        sent += 1;
        if sent % 250 == 0 {
            let mut all = std::mem::take(&mut *delays.lock().unwrap());
            all.sort_by(f64::total_cmp);
            let at = |percent: usize| all.get(all.len() * percent / 100).copied().unwrap_or(f64::INFINITY);
            println!("voice after {} s: {} of 250 packets, median {:.0} ms, 95 % {:.0} ms", sent / 50, all.len(), at(50), at(95));
        }
    }
}
