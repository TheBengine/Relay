//! Which relay a server picks as its home. Everybody in a call goes through
//! it, so one far away makes every word late.
use iroh::{
    endpoint::{presets, PortmapperConfig},
    tls::CaTlsConfig,
    Endpoint, RelayConfig, RelayMap, RelayMode, RelayUrl, Watcher,
};
use iroh_relay::{
    server::{testing::server_config, Server},
    RelayQuicConfig,
};
use std::{sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream, UdpSocket},
    sync::mpsc,
    time::{sleep, sleep_until, timeout, Instant},
};

/// A TCP connection where every byte takes `delay` to arrive.
fn late(near: TcpStream, far: TcpStream, delay: Duration) {
    near.set_nodelay(true).unwrap();
    far.set_nodelay(true).unwrap();
    let ((a, b), (c, d)) = (near.into_split(), far.into_split());
    for (mut from, mut to) in [(a, d), (c, b)] {
        let (tx, mut rx) = mpsc::unbounded_channel::<(Instant, Vec<u8>)>();
        tokio::spawn(async move {
            let mut buffer = vec![0; 16 * 1024];
            while let Ok(n @ 1..) = from.read(&mut buffer).await {
                if tx.send((Instant::now() + delay, buffer[..n].to_vec())).is_err() {
                    return;
                }
            }
        });
        tokio::spawn(async move {
            while let Some((due, bytes)) = rx.recv().await {
                sleep_until(due).await;
                if to.write_all(&bytes).await.is_err() {
                    return;
                }
            }
        });
    }
}

/// A relay `delay` away. One that is `silent` never answers over UDP, which is
/// how the relays are measured, and works in every other way.
async fn relay(delay: Duration, silent: bool) -> (Server, RelayConfig) {
    let server = Server::spawn(server_config()).await.unwrap();
    let (https, quic) = (server.https_addr().unwrap(), server.quic_addr().unwrap());
    let line = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("https://localhost:{}", line.local_addr().unwrap().port());
    tokio::spawn(async move {
        while let Ok((near, _)) = line.accept().await {
            tokio::spawn(async move {
                // Setting up the connection takes a round trip too.
                sleep(delay * 2).await;
                if let Ok(far) = TcpStream::connect(https).await {
                    late(near, far, delay);
                }
            });
        }
    });
    let udp = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let port = udp.local_addr().unwrap().port();
    let to_relay = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    to_relay.connect(("127.0.0.1", quic.port())).await.unwrap();
    tokio::spawn(async move {
        let (mut out, mut back) = ([0; 2048], [0; 2048]);
        let mut client = None;
        loop {
            tokio::select! {
                Ok((n, from)) = udp.recv_from(&mut out) => {
                    client = Some(from);
                    let (to, packet) = (to_relay.clone(), out[..n].to_vec());
                    if !silent {
                        tokio::spawn(async move { sleep(delay).await; let _ = to.send(&packet).await; });
                    }
                }
                Ok(n) = to_relay.recv(&mut back) => {
                    let (to, packet) = (udp.clone(), back[..n].to_vec());
                    if let Some(client) = client {
                        tokio::spawn(async move { sleep(delay).await; let _ = to.send_to(&packet, client).await; });
                    }
                }
            }
        }
    });
    let url: RelayUrl = url.parse().unwrap();
    (server, RelayConfig::new(url, Some(RelayQuicConfig::new(port))))
}

/// The public relays as a home in Denmark sees them: one near, three far.
/// Returns the delay to the near one, its address, and what an endpoint picks.
async fn home(near_is_silent: bool, watch: Duration) -> (RelayUrl, Vec<RelayUrl>) {
    let mut relays = Vec::new();
    for (ms, silent) in [(12, near_is_silent), (46, false), (70, false), (110, false)] {
        relays.push(relay(Duration::from_millis(ms), silent).await);
    }
    let near = relays[0].1.url.clone();
    let map = RelayMap::from_iter(relays.iter().map(|(_, config)| config.clone()));
    let endpoint = Endpoint::builder(presets::Minimal)
        .portmapper_config(PortmapperConfig::Disabled)
        .ca_tls_config(CaTlsConfig::insecure_skip_verify())
        .relay_mode(RelayMode::Custom(map))
        .bind()
        .await
        .unwrap();
    let mut status = endpoint.home_relay_status();
    let mut picked = Vec::new();
    let end = Instant::now() + watch;
    loop {
        for relay in status.get() {
            if picked.last() != Some(relay.url()) {
                picked.push(relay.url().clone());
            }
        }
        if timeout(end - Instant::now(), status.updated()).await.is_err() {
            break;
        }
    }
    endpoint.close().await;
    (near, picked)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_near_relay_is_home_also_when_it_does_not_answer_over_udp() {
    let (near, picked) = home(true, Duration::from_secs(5)).await;
    assert_eq!(picked, [near]);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_near_relay_is_home_when_everything_answers() {
    let (near, picked) = home(false, Duration::from_secs(3)).await;
    assert_eq!(picked, [near]);
}

/// The endpoint measures again every 20 to 26 seconds, then only one relay.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes a minute"]
async fn the_near_relay_stays_home() {
    let (near, picked) = home(true, Duration::from_secs(58)).await;
    assert_eq!(picked, [near]);
}
