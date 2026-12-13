//! Opt-in standby process. The host feed and the private voting endpoint
//! share one durable voter. The second co-host is the only voting peer.
use super::{client, feed_key_path, CohostKey};
use crate::{
    takeover_cohost::Follower, takeover_failover as election, takeover_transport as transport,
};
use relay_protocol::takeover::{AuthoritySet, CandidateAccept};
use serde::Deserialize;
use std::{
    net::SocketAddr,
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    source: String,
    #[serde(default, rename = "community")]
    _community: Option<String>,
    listen: SocketAddr,
    access: String,
    peer: String,
    peer_access: String,
}

impl Config {
    fn validate(&self) -> Result<(), &'static str> {
        if !self.listen.ip().is_loopback()
            || self.listen.port() == 0
            || self.access == self.peer_access
        {
            return Err("Use a private loopback listener and distinct vote credentials");
        }
        let source = url::Url::parse(&self.source).map_err(|_| "Invalid source origin")?;
        if source.scheme() != "https"
            || source.host_str().is_none()
            || source.path() != "/"
            || source.query().is_some()
            || source.fragment().is_some()
            || !source.username().is_empty()
            || source.password().is_some()
        {
            return Err("Expected the enrolled source HTTPS origin");
        }
        Ok(())
    }
}

pub(super) fn preflight(dir: &Path, source: &str) -> Result<(), String> {
    let bytes = crate::handover_transfer::read_file(&dir.join("watch.json"), 16384)
        .map_err(|_| "Set up private voting in watch.json on this computer first.")?;
    let cfg: Config = serde_json::from_slice(&bytes).map_err(|_| "Invalid watch.json")?;
    cfg.validate()?;
    if cfg.source.trim_end_matches('/') != source.trim_end_matches('/') {
        return Err("The standby is configured for a different source.".into());
    }
    transport::Target::https(&cfg.peer, cfg.peer_access).map_err(|e| e.0.to_string())?;
    if cfg.access.len() != 64 || !cfg.access.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()) {
        return Err("Invalid private voting key.".into());
    }
    std::net::TcpListener::bind(cfg.listen).map_err(|_| "The private voting port is busy.")?;
    Ok(())
}

pub async fn watch_until_elected(dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let _guard = super::lock_copy(dir)?;
    if dir.join(election::PROMOTED).try_exists()? {
        return election::saved_mandate(dir)
            .and_then(|m| election::mandate_route(&m))
            .map(|_| ())
            .ok_or_else(|| {
                "Incomplete prior promotion; inspect the standby before restarting".into()
            });
    }
    let cfg: Config = serde_json::from_slice(&crate::handover_transfer::read_file(
        &dir.join("watch.json"),
        16384,
    )?)?;
    cfg.validate()?;
    let peer = transport::Target::https(&cfg.peer, cfg.peer_access).map_err(|e| e.0)?;
    let mut peers = transport::HttpVotePeers::new(vec![peer]);
    let (set, _): (AuthoritySet, CandidateAccept) = serde_json::from_slice(
        &crate::handover_transfer::read_file(&dir.join("agreement.json"), 65536)?,
    )?;
    let feed = std::fs::read_to_string(feed_key_path(dir))?;
    let feed = feed.trim();
    if feed.is_empty() {
        return Err("Missing live feed key".into());
    }
    let follower = CohostKey::open(dir)
        .and_then(|k| k.follower())
        .map_err(|e| e.to_string())?;
    let replica = follower.into_replica();
    // Give the first candidate a full ballot timeout before the second
    // starts. Random jitter prevents repeated split votes after a partition.
    let delay = if replica.identity() == &set.body.candidates[0] {
        Duration::ZERO
    } else {
        Duration::from_secs(8)
    };
    let shared = Arc::new(Mutex::new(replica));
    let router = transport::vote_router(shared.clone(), cfg.access).map_err(|e| e.0)?;
    let listener = tokio::net::TcpListener::bind(cfg.listen).await?;
    let http = client().ok_or("Cannot create feed client")?;
    let origin = cfg.source.trim_end_matches('/');
    // A cold or stale copy cannot vote until this process has observed the live source.
    let mut endpoint = Some((listener, router));
    let mut listening = None;
    let mut next_ballot = Instant::now();
    loop {
        let request = {
            let r = crate::lock(&shared);
            crate::takeover_live::FeedRequest {
                key: feed.to_owned(),
                after: r.tip().index,
                applied: r.applied().index,
            }
        };
        let response = http
            .post(format!("{origin}/api/hosting/takeover/feed"))
            .json(&request)
            .timeout(Duration::from_secs(21))
            .send()
            .await;
        if let Ok(mut response) = response {
            if listening.is_none() && response.status() == reqwest::StatusCode::NOT_FOUND {
                // The first verified co-host can arrive before the second.
                tokio::time::sleep(Duration::from_secs(2)).await;
                continue;
            }
            if response.status().is_client_error() {
                return Err("Source refused the enrolled feed; check co-host membership".into());
            }
            if response.status().is_success() {
                // A disconnect after the headers is still a missed poll. Never
                // apply a partial batch or exit just as the host goes away.
                let mut bytes = Vec::new();
                let complete = loop {
                    match response.chunk().await {
                        Ok(Some(chunk)) => {
                            if bytes.len() + chunk.len() > 64 * 1024 * 1024 {
                                return Err("Live feed exceeded the batch limit".into());
                            }
                            bytes.extend_from_slice(&chunk);
                        }
                        Ok(None) => break true,
                        Err(_) => break false,
                    }
                };
                if complete {
                    let answers = {
                        let mut r = crate::lock(&shared);
                        let body =
                            Follower::apply_to(&mut r, &bytes, feed).map_err(|e| e.to_string())?;
                        r.heard_live_feed();
                        body
                    };
                    if listening.is_none() {
                        let (listener, router) = endpoint.take().expect("single voting listener");
                        eprintln!("Standby is following live changes and serving private votes.");
                        listening =
                            Some(tokio::spawn(
                                async move { axum::serve(listener, router).await },
                            ));
                    }
                    let _ = http
                        .post(format!("{origin}/api/hosting/takeover/answers"))
                        .timeout(Duration::from_secs(5))
                        .header("content-type", "application/json")
                        .body(answers)
                        .send()
                        .await;
                    continue;
                }
            }
        }
        if let Some(task) = &listening {
            if task.is_finished() {
                return Err("Private voting listener stopped".into());
            }
            if Instant::now() < next_ballot {
                tokio::time::sleep(Duration::from_secs(2)).await;
                continue;
            }
            let won = tokio::task::block_in_place(|| {
                let mut r = crate::lock(&shared);
                if r.silent_for(Instant::now()) >= election::HOST_SILENCE + delay {
                    next_ballot = Instant::now()
                        + Duration::from_secs(
                            12 + u64::from(uuid::Uuid::new_v4().as_bytes()[0] % 11),
                        );
                }
                let (_, mandate) =
                    election::attempt(&mut r, &set, &mut peers, delay, Instant::now());
                mandate
                    .map(|m| election::promote(&mut r, &m, dir))
                    .transpose()
            })
            .map_err(|e| e.0)?;
            if won.is_some() {
                task.abort();
                return Ok(());
            }
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn config_requires_loopback_listener_distinct_keys_and_https() {
        let mut cfg = Config {
            source: "https://source.example".into(),
            _community: None,
            peer: "https://peer.example".into(),
            listen: "127.0.0.1:41000".parse().unwrap(),
            access: "a1".repeat(32),
            peer_access: "b1".repeat(32),
        };
        assert!(cfg.validate().is_ok());
        cfg.listen = "0.0.0.0:41000".parse().unwrap();
        assert!(cfg.validate().is_err());
        cfg.listen = "127.0.0.1:41000".parse().unwrap();
        for url in [
            "http://source.example",
            "https://name@source.example",
            "https://source.example/a",
            "https://source.example/?key",
        ] {
            cfg.source = url.into();
            assert!(cfg.validate().is_err());
        }
        cfg.source = "https://source.example".into();
        cfg.access = cfg.peer_access.clone();
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn only_one_process_can_own_a_standby() {
        let root = tempfile::tempdir().unwrap();
        let lock = super::super::lock_copy(root.path()).unwrap();
        assert!(super::super::lock_copy(root.path()).is_err());
        drop(lock);
        assert!(super::super::lock_copy(root.path()).is_ok());
    }
}
