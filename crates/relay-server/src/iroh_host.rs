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
    turn_bytes: Arc<AtomicU64>,
    counted: u64,
    /// When to look next, and when the sign-in handed over is to be replaced.
    look: Instant,
    renew: Instant,
}

const LOOK: Duration = Duration::from_secs(600);
const RENEW: Duration = Duration::from_secs(12 * 60 * 60);

impl Host {
    /// Gives the helper this server's own sign-in for a TURN server, for friends
    /// who cannot reach it, and counts what went through.
    pub async fn offer_turn(&mut self, state: &AppState) {
        if !state.offers_turn() || Instant::now() < self.look {
            return;
        }
        self.look = Instant::now() + LOOK;
        let bytes = self.turn_bytes.load(Ordering::Acquire);
        let want = Instant::now() >= self.renew;
        let request = relay_protocol::TurnRequest { used_bytes: bytes - self.counted, want };
        let Some(answer) = state.turn_answer(request).await else { return };
        self.counted = bytes;
        if answer.server.is_none() && !answer.spent {
            return;
        }
        // Once the month is spent, ask again as soon as there is a new one.
        self.renew = Instant::now() + if answer.spent { LOOK } else { RENEW };
        let Ok(mut line) = serde_json::to_vec(&answer.server) else { return };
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
    let turn_bytes = Arc::<AtomicU64>::default();
    let told = turn_bytes.clone();
    tokio::spawn(async move {
        loop {
            let mut line = Vec::new();
            if !matches!((&mut reader).take(4096).read_until(b'\n', &mut line).await, Ok(size) if size > 0) {
                return;
            }
            let line: serde_json::Value = serde_json::from_slice(&line).unwrap_or_default();
            if let Some(bytes) = line["turn_bytes"].as_u64() {
                told.fetch_max(bytes, Ordering::AcqRel);
            }
        }
    });
    let now = Instant::now();
    Ok(Host { process: child, turn_bytes, counted: 0, look: now, renew: now })
}
