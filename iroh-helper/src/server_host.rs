//! Dedicated host for the Linux service. Only the parent owns the pipes.
use anyhow::{ensure, Result};
use relay_iroh::{
    host::{HostConfig, HostService},
    token, Network,
};
use std::{
    io::{BufRead, Read, Write},
    path::PathBuf,
    time::Duration,
};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    state: PathBuf,
    peer_port: u16,
    udp_port: u16,
    ingress: String,
}

pub async fn run(network: Network) -> Result<()> {
    let mut line = Vec::new();
    let mut input = std::io::stdin().lock();
    input.by_ref().take(8192).read_until(b'\n', &mut line)?;
    ensure!(line.last() == Some(&b'\n'));
    let start: Start = serde_json::from_slice(&line)?;
    drop(input);
    ensure!(start.state.is_absolute() && (32..=256).contains(&start.ingress.len()));
    let mut dir = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        dir.mode(0o700);
    }
    dir.recursive(true).create(&start.state)?;
    let meta = std::fs::symlink_metadata(&start.state)?;
    ensure!(meta.is_dir() && !meta.is_symlink());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        ensure!(meta.permissions().mode() & 0o077 == 0);
    }
    let (secret_key, token) = token::load_host_identity(&start.state)?;
    let loopback = network == Network::Loopback;
    let host = HostService::start(HostConfig {
        secret_key,
        token: token.clone(),
        ingress_token: start.ingress,
        peer_port: start.peer_port,
        udp_port: start.udp_port,
        media_udp_port: 0,
        network,
    })
    .await?;
    // Give the endpoint time to include its home relay in the offer.
    if !loopback {
        let _ = host.wait_online(Duration::from_secs(8)).await;
    }
    // The parent publishes the route to authenticated clients only.
    let ready = serde_json::json!({"endpoint_id":host.endpoint_id().to_string(),
        "relay":host.relay_url(), "token":token});
    // Debug fixtures have no public address directory.
    let ready = if cfg!(debug_assertions)
        && loopback
        && std::env::var_os("RELAY_TEST_HOST_DIRECT").is_some()
    {
        serde_json::json!({"route":ready, "direct":host.addr().ip_addrs().collect::<Vec<_>>()})
    } else {
        ready
    };
    writeln!(std::io::stdout(), "{ready}")?;
    std::io::stdout().flush()?;
    // Losing the parent must not leave the endpoint running.
    let _ = tokio::task::spawn_blocking(|| std::io::stdin().read(&mut [0u8])).await;
    let _ = tokio::time::timeout(Duration::from_secs(3), host.stop()).await;
    Ok(())
}
