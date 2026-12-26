//! A friend who only gets through iroh's relay, for the app's own test
//! `a_hosting_app_takes_a_turn_sign_in_for_a_stuck_friend`.
//! Offline acceptance driver, never included in the distributed helper.
//!
//! Prints the address of its relay, reads `ENDPOINT_ID TOKEN` of the host, and
//! stays connected until its standard input ends.
use anyhow::{Context, Result};
use relay_iroh::{
    client::{Client, RouteSpec},
    Network,
};
use tokio::io::AsyncBufReadExt;

#[tokio::main]
async fn main() -> Result<()> {
    use iroh_relay::server::{RelayConfig, Server, ServerConfig};
    let mut config = ServerConfig::default();
    config.relay = Some(RelayConfig::new(([127, 0, 0, 1], 0)));
    let relay = Server::spawn(config).await?;
    let url: iroh::RelayUrl = format!("http://{}", relay.http_addr().context("the relay has no address")?).parse()?;
    println!("{url}");
    let mut lines = tokio::io::BufReader::new(tokio::io::stdin()).lines();
    let line = lines.next_line().await?.context("no host was named")?;
    let (id, token) = line.split_once(' ').context("ENDPOINT_ID TOKEN")?;
    let client = Client::new(Network::OnlyRelay(url.clone())).await?;
    let spec = RouteSpec { id: id.parse()?, relay: Some(url), token: token.into(), direct: Vec::new() };
    let _route = client.route(spec).await?;
    println!("connected");
    while lines.next_line().await?.is_some() {}
    Ok(())
}
