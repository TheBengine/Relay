//! Same pipe contract as the Linux supervisor, with loopback-only Iroh.
#![cfg(debug_assertions)]
mod common;
use relay_iroh::{
    client::{Client, RouteSpec},
    Network,
};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[tokio::test]
async fn supervised_host_routes_messages_and_retains_identity() {
    let dir = std::env::temp_dir().join(format!(
        "relay-host-{}",
        relay_iroh::token::new_token().unwrap()
    ));
    let community = common::community().await;
    let mut previous = None;
    for _ in 0..2 {
        let mut child = Command::new(env!("CARGO_BIN_EXE_relay-iroh"))
            .arg("--server-host")
            .env("RELAY_IROH_NETWORK", "loopback")
            .env("RELAY_TEST_HOST_DIRECT", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let start = serde_json::json!({"state":dir,"peer_port":community.tcp,
            "udp_port":community.udp,"ingress":common::INGRESS});
        writeln!(child.stdin.as_mut().unwrap(), "{start}").unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let ready: serde_json::Value = serde_json::from_str(&line).unwrap();
        let id = ready["route"]["endpoint_id"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap();
        if let Some(old) = previous {
            assert_eq!(old, id);
        }
        previous = Some(id);
        let client = Client::new(Network::Loopback).await.unwrap();
        let spec = RouteSpec {
            id,
            relay: None,
            direct: serde_json::from_value(ready["direct"].clone()).unwrap(),
            token: ready["route"]["token"].as_str().unwrap().to_owned(),
        };
        let route = client.route(spec).await.unwrap();
        let (status, body) = common::http(route.http, &common::get("/api/messages", "")).await;
        assert!(status.contains("200"));
        let seen: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(seen["ingress"], common::INGRESS);
        client.close().await;
        drop(child.stdin.take());
        let start = Instant::now();
        while child.try_wait().unwrap().is_none() {
            if start.elapsed() > Duration::from_secs(8) {
                let _ = child.kill();
                panic!("host survived parent pipe");
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(child.wait().unwrap().success());
    }
    for file in ["host.identity", "host.key", "admission.token"] {
        std::fs::remove_file(dir.join(file)).unwrap();
    }
    std::fs::remove_dir(dir).unwrap();
}
