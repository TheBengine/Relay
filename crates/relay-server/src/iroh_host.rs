//! Supervise the sibling helper. The host identity stays in its own directory;
//! the private listener and per-run ingress capability never leave this machine.
use relay_server::AppState;
use std::{
    path::Path,
    process::Stdio,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

/// The running helper. Only its standard input keeps it alive.
pub struct Host {
    pub process: tokio::process::Child,
    /// How often the helper asked for a TURN server, and what was answered.
    asked: Arc<AtomicU64>,
    answered: u64,
    /// The station whose address it borrows now.
    station: Arc<std::sync::Mutex<Option<String>>>,
    /// The station that was offered last.
    offered: Option<(String, Instant)>,
    not_before: Instant,
}

const AGAIN: Duration = Duration::from_secs(300);
/// A station which was offered this recently and is asked for again did not work.
const FAILED: Duration = Duration::from_secs(60);

impl Host {
    /// Gives the helper this server's own sign-in for a TURN server when a friend
    /// cannot reach it, or when most of the last one is used.
    pub async fn offer_turn(&mut self, state: &AppState) {
        let asked = self.asked.load(Ordering::Acquire);
        if asked == self.answered || !state.offers_turn() || Instant::now() < self.not_before {
            return;
        }
        let in_use = self.station.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let failed = self.offered.take().filter(|(_, at)| at.elapsed() < FAILED).map(|(station, _)| station);
        let Some(server) = state.turn_for_own_host(in_use, failed).await else {
            self.not_before = Instant::now() + AGAIN;
            return;
        };
        self.answered = asked;
        self.offered = Some((server.address.clone(), Instant::now()));
        let Ok(mut line) = serde_json::to_vec(&server) else { return };
        line.push(b'\n');
        if let Some(input) = self.process.stdin.as_mut() {
            let _ = tokio::time::timeout(Duration::from_secs(2), input.write_all(&line)).await;
        }
    }
}

pub async fn start(
    state: &AppState,
    data: &Path,
    peer_port: u16,
    udp_port: u16,
    ingress: &str,
) -> Result<Host, Box<dyn std::error::Error>> {
    let path = std::env::current_exe()?
        .with_file_name(format!("relay-iroh{}", std::env::consts::EXE_SUFFIX));
    let mut command = tokio::process::Command::new(path);
    command
        .arg("--server-host")
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .env_clear();
    // CREATE_NO_WINDOW: a Windows host must not open a terminal for the helper.
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    for key in [
        "SystemRoot",
        "TEMP",
        "TMP",
        "HOME",
        "SSL_CERT_FILE",
        "SSL_CERT_DIR",
    ] {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
    #[cfg(debug_assertions)]
    if std::env::var("RELAY_IROH_NETWORK").as_deref() == Ok("loopback") {
        command.env("RELAY_IROH_NETWORK", "loopback");
    }
    let mut child = command.spawn()?;
    let request = serde_json::json!({"state":data.join("iroh-host"),"peer_port":peer_port,
        "udp_port":udp_port,"ingress":ingress});
    let mut bytes = serde_json::to_vec(&request)?;
    bytes.push(b'\n');
    let mut reply = Vec::new();
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    tokio::time::timeout(Duration::from_secs(20), async {
        child.stdin.as_mut().unwrap().write_all(&bytes).await?;
        (&mut reader).take(4096).read_until(b'\n', &mut reply).await
    })
    .await??;
    if reply.last() != Some(&b'\n') {
        return Err("Missing Iroh host response".into());
    }
    let route = serde_json::from_slice(&reply).map_err(|_| "Invalid Iroh host response")?;
    state.install_iroh_host(route)?;
    let asked = Arc::<AtomicU64>::default();
    let asks = asked.clone();
    let station = Arc::<std::sync::Mutex<Option<String>>>::default();
    let using = station.clone();
    tokio::spawn(async move {
        loop {
            let mut line = Vec::new();
            if !matches!((&mut reader).take(4096).read_until(b'\n', &mut line).await, Ok(size) if size > 0) {
                return;
            }
            let line: serde_json::Value = serde_json::from_slice(&line).unwrap_or_default();
            if line["turn_missing"] == true {
                *using.lock().unwrap_or_else(|e| e.into_inner()) = line["station"].as_str().map(str::to_owned);
                asks.fetch_add(1, Ordering::AcqRel);
            }
        }
    });
    Ok(Host { process: child, asked, answered: 0, station, offered: None, not_before: Instant::now() })
}
