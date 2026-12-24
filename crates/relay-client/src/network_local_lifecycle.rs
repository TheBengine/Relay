//! App-owned local hosting. Remote servers and other installations are untouched.
use super::*;
use crate::local_host::{AppHost, Identity};

pub(super) struct OwnedLocal {
    data: PathBuf,
    executable: PathBuf,
    identity: Identity,
}

impl Worker {
    fn local_restored(&self, data: &std::path::Path) {
        if let Some(plan) = AppHost::load(data) {
            self.emit(Update::LocalRestored {
                iroh_only: plan.mode == "iroh",
                address: plan.address.map(|address| format!("http://{address}:4580")),
            });
        }
    }
    pub(super) fn remember_local_host(
        &mut self,
        server: PathBuf,
        data: PathBuf,
    ) -> Result<(), String> {
        let identity = self
            .local_identity()
            .ok_or("Your local server is not ready yet.")?;
        let managed = crate::local_host::read_record(&data.join("managed-instance.json"))
            .map_err(|_| "Cannot confirm your local server's saved identity.")?;
        let previous = AppHost::load(&data);
        let mut plan = AppHost {
            server_id: identity.server_id.clone(),
            mode: "local".into(),
            address: None,
            // Saving where the server runs now must not undo the member's choice.
            lan_discovery: crate::local_host::lan_choice(&data),
            iroh: false,
        };
        crate::local_host::validate_app_host(&plan, &managed, &data, &server)?;
        if managed["instance_id"].as_str() != Some(identity.instance_id.as_str())
            || managed["pid"].as_u64() != Some(identity.pid.into())
        {
            return Err("Your local server changed while it was starting.".into());
        }
        if data.join("stack-instance.json").exists() {
            let stack = crate::local_host::read_record(&data.join("stack-instance.json"))
                .map_err(|_| "Cannot read your local server's sharing choice.")?;
            crate::local_host::validate_sharing_switch(
                &identity.server_id,
                &identity,
                &managed,
                &stack,
            )?;
            match stack["hosting_mode"].as_str() {
                Some("embedded") => {
                    let address = stack["embedded_ipv4"]
                        .as_str()
                        .ok_or("Missing private sharing address.")?;
                    if address == crate::iroh_route::ONLY_ADDRESS {
                        plan.mode = "iroh".into();
                    } else {
                        plan.mode = "embedded".into();
                        plan.address = Some(address.into());
                        plan.iroh = previous.is_some_and(|previous| {
                            previous.iroh
                                && previous.server_id == plan.server_id
                                && previous.address == plan.address
                        });
                    }
                }
                Some("tailscale") => {
                    plan.mode = "tailscale".into();
                    plan.address = stack["tailscale_ipv4"].as_str().map(str::to_owned);
                }
                _ => {}
            }
        }
        // Track ownership even when saving the next-start choice fails.
        self.owned_local = Some(OwnedLocal {
            data: data.clone(),
            executable: server,
            identity,
        });
        plan.save(&data)
    }

    pub(super) fn restore_app_host(
        &mut self,
        server: PathBuf,
        data: PathBuf,
        expected: String,
    ) -> Result<(), String> {
        if self.handover_runtime.is_some()
            || self
                .handover_job
                .as_ref()
                .is_some_and(|(j, _)| j.is_hosting())
        {
            return Err("The transferred community is already running or being prepared. No other local host was started.".into());
        }
        let managed = crate::local_host::read_record(&data.join("managed-instance.json"))
            .map_err(|_| "Cannot read your local server's saved identity.")?;
        let plan = match AppHost::load(&data) {
            Some(plan) => plan,
            None if data.join("app-host.json").exists() => return Err(
                "Your saved hosting choice could not be read. Start your server again from Relay."
                    .into(),
            ),
            None => {
                // Migrate older app hosts from their saved community identity.
                let mut plan = AppHost {
                    server_id: expected.clone(),
                    mode: "local".into(),
                    address: None,
                    lan_discovery: false,
                    iroh: false,
                };
                if let Ok(stack) = crate::local_host::read_record(&data.join("stack-instance.json"))
                {
                    if stack["server_id"].as_str() == Some(expected.as_str()) {
                        match stack["hosting_mode"].as_str() {
                            Some("embedded")
                                if stack["embedded_ipv4"].as_str()
                                    == Some(crate::iroh_route::ONLY_ADDRESS) =>
                            {
                                plan.mode = "iroh".into()
                            }
                            Some("embedded") => {
                                plan.mode = "embedded".into();
                                plan.address = stack["embedded_ipv4"].as_str().map(str::to_owned);
                            }
                            Some("tailscale") => {
                                plan.mode = "tailscale".into();
                                plan.address = stack["tailscale_ipv4"].as_str().map(str::to_owned);
                            }
                            _ => {}
                        }
                    }
                }
                plan
            }
        };
        if plan.server_id != expected || !data.join("relay.sqlite3").is_file() {
            return Err("Your saved local server has changed. Its data was left untouched.".into());
        }
        let already_running = self.local_server_ready();
        if let Err(error) = crate::local_host::validate_app_host(&plan, &managed, &data, &server) {
            if already_running { return Err(error); }
            let bundled = crate::local_host::server_binary()
                .ok_or("The bundled server is missing. Reinstall Relay to restore it.")?;
            if !server.canonicalize().ok().zip(bundled.canonicalize().ok()).is_some_and(|(a, b)| a == b) {
                return Err(error);
            }
            let report = crate::local_host::stopped_server_report(&server, &data)
                .ok_or("The current Relay version could not read your saved server. Its data was left untouched.")?;
            crate::local_host::validate_stopped_package(&plan, &managed, &data, &server, &bundled, &report)?;
        }
        if self
            .owned_local
            .as_ref()
            .is_some_and(|owned| owned.identity.server_id == expected)
            && self
                .local_identity()
                .is_some_and(|live| live.server_id == expected)
        {
            self.local_restored(&data);
            return Ok(());
        }
        self.restoring_local = true;
        if already_running {
            let result = self
                .remember_local_host(server, data.clone())
                .and_then(|_| match plan.mode.as_str() {
                    "iroh" => {
                        self.attach_embedded_host(&data, crate::iroh_route::ONLY_ADDRESS, true)
                    }
                    "embedded" => {
                        let address = plan.address.as_deref().unwrap();
                        let tailscale = self.attach_embedded_host(&data, address, false);
                        if plan.iroh {
                            self.attach_embedded_host(&data, address, true)
                        } else {
                            tailscale
                        }
                    }
                    _ => Ok(()),
                });
            self.restoring_local = false;
            if result.is_ok() {
                self.local_restored(&data);
            }
            return result;
        }
        let command = match plan.mode.as_str() {
            "iroh" => Command::HostIroh {
                server: server.clone(),
                data: data.clone(),
                alone: false,
            },
            "embedded" => Command::HostEmbedded {
                server: server.clone(),
                data: data.clone(),
                address: plan.address.clone().unwrap(),
            },
            "tailscale" => Command::HostTailscale {
                server: server.clone(),
                data: data.clone(),
                address: plan.address.clone().unwrap(),
            },
            _ => Command::HostLocal {
                server: server.clone(),
                data: data.clone(),
            },
        };
        let mut result = self.handle(command);
        if plan.iroh && plan.mode == "embedded" {
            // Tailscale may be signed out or away. Friends who joined without it
            // must still find the server, so it starts and is shared either way.
            let address = plan.address.as_deref().unwrap_or_default();
            if result.is_err() && !self.local_server_ready() {
                result = stack_files(&server).and_then(|(stack, sfu)| {
                    self.host_stack(server.clone(), data.clone(), stack, sfu, None, Some(address.into()))
                });
            }
            if self.local_server_ready() {
                result = self.attach_embedded_host(&data, address, true);
            }
        }
        self.restoring_local = false;
        if result.is_ok() {
            self.local_restored(&data);
        }
        result
    }

    pub(super) fn ensure_app_host(
        &mut self,
        url: &str,
        expected: Option<&str>,
    ) -> Result<(), String> {
        if !crate::local_host::is_local_url(url) || self.local_server_ready() {
            return Ok(());
        }
        // A remembered login can arrive while the received host is still in
        // standby. It must not silently launch this installation's old default
        // database on the same port through the internal restore path.
        if self
            .handover_job
            .as_ref()
            .is_some_and(|(j, _)| j.is_hosting())
        {
            return Err("This PC's transferred community is still starting. Try connecting again when it is ready.".into());
        }
        if self.handover_runtime.is_some() {
            return Err(
                "The transferred community is not responding. Restart that host from Relay.".into(),
            );
        }
        match crate::handover_runtime::remembered() {
            Ok(Some(_)) => {
                self.restore_handover_host()?;
                return Err("This PC's transferred community is starting. Try connecting again when it is ready.".into());
            }
            Err(fault) => {
                return Err(format!(
                    "The saved transferred host could not be opened. {}",
                    fault.message()
                ))
            }
            Ok(None) => {}
        }
        let data = crate::local_host::data_directory()?;
        let Some(expected) = expected
            .map(str::to_owned)
            .or_else(|| AppHost::load(&data).map(|p| p.server_id))
        else {
            return Ok(());
        };
        let server = crate::local_host::server_binary()
            .ok_or("The bundled local server is missing. Reinstall Relay to restore it.")?;
        self.restore_app_host(server, data, expected)
    }

    /// Stops this PC's server because another one takes its place. Its sharing
    /// ends with it, or the next server could not be shared.
    pub(super) fn close_to_switch(&mut self) -> Result<(), String> {
        let server_id = self.owned_local.as_ref().map(|owned| owned.identity.server_id.clone());
        self.close_app_host()?;
        if let Some(server_id) = server_id {
            for ended in [
                crate::iroh_route::unhost(&server_id),
                crate::embedded_network::unhost(&server_id),
            ] {
                if let Err(error) = ended {
                    log_line!("host", "the sharing of the server before was not ended: {error}");
                }
            }
        }
        Ok(())
    }

    /// A fresh health identity plus the private runtime token authorizes stopping
    /// just this instance. No stored PID is used for killing a process.
    pub(super) fn close_app_host(&mut self) -> Result<(), String> {
        // A timeout or refused shutdown must remain retryable. Forget ownership
        // only after this exact host has stopped, not before requesting it.
        let Some(owned) = self.owned_local.as_ref() else {
            return Ok(());
        };
        let Some(live) = self.local_identity() else {
            // A server that crashed cannot answer and cannot remove its
            // record. Waiting for it would block every close and update.
            if !self.local_server_ready()
                && crate::local_host::process_gone(owned.identity.pid, &owned.executable)
            {
                let _ = std::fs::remove_file(owned.data.join("server-runtime.json"));
                self.owned_local = None;
                self.local_server = None;
                return Ok(());
            }
            if owned.data.join("server-runtime.json").exists()
                || owned.data.join("stack-instance.json").exists()
                || self.local_server_ready()
            {
                return Err("Your local server did not answer. Wait a moment, then retry. Your server data is kept.".into());
            }
            self.owned_local = None;
            self.local_server = None;
            return Ok(());
        };
        if live.server_id != owned.identity.server_id
            || live.instance_id != owned.identity.instance_id
            || live.pid != owned.identity.pid
        {
            return Err("The local server changed; Relay left the new instance running.".into());
        }
        let read = |name: &str| {
            crate::local_host::read_record(&owned.data.join(name))
                .map_err(|_| "Cannot confirm the local server for normal shutdown.")
        };
        let runtime = read("server-runtime.json")?;
        let managed = read("managed-instance.json")?;
        let plan = AppHost {
            server_id: live.server_id.clone(),
            mode: "local".into(),
            address: None,
            lan_discovery: false,
            iroh: false,
        };
        crate::local_host::validate_app_host(&plan, &managed, &owned.data, &owned.executable)?;
        for record in [&runtime, &managed] {
            if record["server_id"].as_str() != Some(live.server_id.as_str())
                || record["instance_id"].as_str() != Some(live.instance_id.as_str())
                || record["pid"].as_u64() != Some(live.pid.into())
            {
                return Err("The local server's shutdown identity does not match.".into());
            }
        }
        let response = self.http.post("http://127.0.0.1:4580/api/local/shutdown")
            .bearer_auth(runtime["shutdown_token"].as_str().ok_or("Missing local shutdown proof.")?)
            .json(&serde_json::json!({"instance_id":live.instance_id,"confirm_server_id":live.server_id}))
            .timeout(Duration::from_secs(2)).send().map_err(network_error)?;
        checked(response)?;
        // The server lets its connections finish (about 3 s) and the
        // supervisor then stops the video server.
        let until = Instant::now() + Duration::from_secs(8);
        let mut gone_since = None;
        while Instant::now() < until {
            if !owned.data.join("server-runtime.json").exists()
                && !owned.data.join("stack-instance.json").exists()
            {
                self.local_server = None;
                self.owned_local = None;
                return Ok(());
            }
            // The supervisor removes the stack's record last. When it could not,
            // the record says nothing: look at the programs themselves, and
            // give a supervisor that is only slow two seconds to finish.
            if !owned.data.join("server-runtime.json").exists()
                && crate::local_host::stack_gone(&owned.data, &live.instance_id)
            {
                let since: &mut Instant = gone_since.get_or_insert_with(Instant::now);
                if since.elapsed() >= Duration::from_secs(2) {
                    log_line!("close", "the server on this PC has stopped, but its record was left behind");
                    self.local_server = None;
                    self.owned_local = None;
                    return Ok(());
                }
            }
            std::thread::sleep(Duration::from_millis(80));
        }
        Err("Your local server is still closing. Wait a moment, then retry.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn refused_shutdown_keeps_ownership_and_the_next_attempt_can_finish() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("host");
        std::fs::create_dir(&data).unwrap();
        let exe = temp.path().join("relay-server.exe");
        std::fs::write(&exe, b"not executed").unwrap();
        let identity = Identity {
            server_id: uuid::Uuid::new_v4().to_string(),
            instance_id: uuid::Uuid::new_v4().to_string(), pid: 42,
        };
        identity.save(&data, &exe).unwrap();
        std::fs::write(data.join("relay.sqlite3"), b"preserved database").unwrap();
        std::fs::write(data.join("host-key.v1"), b"preserved key").unwrap();
        let mut health = serde_json::to_value(&identity).unwrap();
        health["ok"] = serde_json::json!(true);
        health["managed_instance"] = serde_json::json!(true);
        let mut runtime = health.clone();
        runtime["shutdown_token"] = serde_json::json!("synthetic-shutdown-proof");
        std::fs::write(data.join("server-runtime.json"), serde_json::to_vec(&runtime).unwrap()).unwrap();
        // All worker HTTP is sent to this test-owned proxy. Port 4580 and any
        // actual installed local host are never contacted by this regression.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let proxy = format!("http://{}", listener.local_addr().unwrap());
        let server_data = data.clone();
        let fixture = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(8);
            for step in 0..4 {
                let mut stream = loop {
                    if let Ok((stream, _)) = listener.accept() { break stream; }
                    assert!(Instant::now() < deadline, "shutdown retry did not reach its fixture");
                    std::thread::sleep(Duration::from_millis(5));
                };
                // On Windows an accepted socket inherits the listener's
                // non-blocking mode, so a read before the request arrives
                // fails with WouldBlock instead of waiting for it.
                stream.set_nonblocking(false).unwrap();
                stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                let mut request = Vec::new();
                loop {
                    let mut chunk = [0; 2048];
                    let read = stream.read(&mut chunk).unwrap();
                    assert!(read > 0);
                    request.extend_from_slice(&chunk[..read]);
                    if let Some(end) = request.windows(4).position(|v| v == b"\r\n\r\n") {
                        let header = String::from_utf8_lossy(&request[..end]);
                        let length: usize = header.lines().find_map(|line| {
                            let (name, value) = line.split_once(':')?;
                            name.eq_ignore_ascii_case("content-length").then(|| value.trim().parse().unwrap())
                        }).unwrap_or(0);
                        if request.len() >= end + 4 + length { break; }
                    }
                }
                let request = String::from_utf8_lossy(&request);
                let (status, body) = if step % 2 == 0 {
                    assert!(request.starts_with("GET ") && request.contains("/health"));
                    (200, health.to_string())
                } else {
                    assert!(request.starts_with("POST ") && request.contains("/api/local/shutdown"));
                    assert!(request.contains("synthetic-shutdown-proof"));
                    if step == 1 { (503, "{}".into()) } else {
                        std::fs::remove_file(server_data.join("server-runtime.json")).unwrap();
                        // Its programs have ended, but the record is left behind.
                        let ended = 0x7fff_fffcu32;
                        let stack = serde_json::json!({
                            "instance_id": health["instance_id"], "relay_pid": ended, "relay_exe": "relay-server.exe",
                            "sfu_pid": ended, "sfu_exe": "livekit-server.exe",
                        });
                        std::fs::write(server_data.join("stack-instance.json"), stack.to_string()).unwrap();
                        (200, "{}".into())
                    }
                };
                write!(stream, "HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        let (tx, _updates) = mpsc::sync_channel(8);
        let mut worker = Worker::new(tx, eframe::egui::Context::default(), Arc::new(AtomicBool::new(false))).unwrap();
        worker.http = reqwest::blocking::Client::builder()
            .proxy(reqwest::Proxy::all(proxy).unwrap()).timeout(Duration::from_secs(2)).build().unwrap();
        worker.owned_local = Some(OwnedLocal { data: data.clone(), executable: exe, identity });
        assert!(worker.close_app_host().is_err());
        assert!(worker.owned_local.is_some(), "a temporary refusal must remain retryable");
        worker.close_app_host().unwrap();
        assert!(worker.owned_local.is_none());
        fixture.join().unwrap();
        assert_eq!(std::fs::read(data.join("relay.sqlite3")).unwrap(), b"preserved database");
        assert_eq!(std::fs::read(data.join("host-key.v1")).unwrap(), b"preserved key");
    }
}
