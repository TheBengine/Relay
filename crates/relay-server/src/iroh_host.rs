//! Supervise the sibling helper. The host identity stays in its own directory;
//! the private listener and per-run ingress capability never leave this machine.
use relay_server::AppState;
use std::{path::Path, process::Stdio, time::Duration};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

pub async fn start(
    state: &AppState,
    data: &Path,
    peer_port: u16,
    udp_port: u16,
    ingress: &str,
) -> Result<tokio::process::Child, Box<dyn std::error::Error>> {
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
    tokio::time::timeout(Duration::from_secs(20), async {
        child.stdin.as_mut().unwrap().write_all(&bytes).await?;
        let mut reader = BufReader::new(child.stdout.take().unwrap().take(4096));
        reader.read_until(b'\n', &mut reply).await
    })
    .await??;
    if reply.last() != Some(&b'\n') {
        return Err("Missing Iroh host response".into());
    }
    let route = serde_json::from_slice(&reply).map_err(|_| "Invalid Iroh host response")?;
    state.install_iroh_host(route)?;
    Ok(child)
}
