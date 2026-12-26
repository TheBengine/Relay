//! Starts and looks after the server a person runs on their own PC. On Windows
//! these are `launch-stack.ps1` and `supervise-stack.ps1`; here Relay's own
//! program does both, in processes of their own, so no script is needed. It
//! takes the same words, writes the same records and gives reasons the same way.

use std::{
    ffi::OsString,
    fs::File,
    net::{Ipv4Addr, TcpStream},
    os::unix::{fs::OpenOptionsExt, fs::PermissionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

use serde_json::{json, Value};

const LAUNCH: &str = "--host-stack";
const SUPERVISE: &str = "--supervise-stack";
const PORT: u16 = 4580;
const UDP_PORT: u16 = 4581;
const SFU_PORT: u16 = 7880;
const SFU_TCP_PORT: u16 = 7881;
const SFU_UDP_PORT: u16 = 7882;

type Outcome<T> = Result<T, String>;

/// The program that starts a stack, as the app calls it.
pub(crate) fn launcher() -> Command {
    // Also right when an update has replaced the program since it started.
    let mut command = Command::new("/proc/self/exe");
    command.arg0("relay").arg(LAUNCH);
    command
}

/// The video server beside the server's program.
pub(crate) fn video_server(server: &Path) -> Option<PathBuf> {
    server.parent().map(|folder| folder.join("livekit-server"))
}

/// Answers the calls above. None for every ordinary start of Relay.
pub(crate) fn run(arguments: &[OsString]) -> Option<i32> {
    let result = match arguments.get(1)?.to_str()? {
        LAUNCH => Plan::read(&arguments[2..]).and_then(|plan| plan.launch()),
        SUPERVISE => arguments
            .get(2)
            .ok_or_else(|| "The server's folder is missing.".to_owned())
            .and_then(|folder| supervise(Path::new(folder))),
        _ => return None,
    };
    Some(match result {
        Ok(()) => 0,
        Err(reason) => {
            println!("RELAY-REASON: {reason}");
            1
        }
    })
}

struct Plan {
    data: PathBuf,
    server: PathBuf,
    sfu: PathBuf,
    tailscale: Option<Ipv4Addr>,
    embedded: Option<Ipv4Addr>,
    peer_port: u16,
    lan: bool,
}

/// An address in 100.64.0.0/10, the only kind a private route has.
fn private_address(text: &str) -> Outcome<Ipv4Addr> {
    text.parse::<Ipv4Addr>()
        .ok()
        .filter(|address| address.octets()[0] == 100 && (64..128).contains(&address.octets()[1]))
        .ok_or_else(|| "The private connection needs its own private IPv4 address.".into())
}

impl Plan {
    fn read(arguments: &[OsString]) -> Outcome<Self> {
        let mut data = None;
        let mut server = None;
        let mut sfu = None;
        let (mut tailscale, mut embedded, mut peer_port, mut lan) = (None, None, 4582, false);
        let mut rest = arguments.iter();
        while let Some(name) = rest.next() {
            let name = name.to_str().ok_or("Unknown hosting choice.")?;
            if name == "-LanDiscovery" {
                lan = true;
                continue;
            }
            let value = rest.next().ok_or("A hosting choice has no value.")?;
            let text = || value.to_str().ok_or("A hosting choice cannot be read.");
            match name {
                "-DataDirectory" => data = Some(PathBuf::from(value)),
                "-ServerBinary" => server = Some(PathBuf::from(value)),
                "-SfuBinary" => sfu = Some(PathBuf::from(value)),
                "-TailscaleIPv4" => tailscale = Some(private_address(text()?)?),
                "-EmbeddedIPv4" => embedded = Some(private_address(text()?)?),
                "-NetworkPeerPort" => {
                    peer_port = text()?.parse().map_err(|_| "The private port cannot be read.")?
                }
                _ => return Err("Unknown hosting choice.".into()),
            }
        }
        if tailscale.is_some() && (embedded.is_some() || lan) {
            return Err("Choose one hosting connection at a time.".into());
        }
        if [0, PORT, SFU_PORT, SFU_TCP_PORT].contains(&peer_port) {
            return Err("The private connection needs a port of its own.".into());
        }
        let absolute = |path: Option<PathBuf>, what: &str| {
            path.filter(|path| path.is_absolute()).ok_or_else(|| format!("{what} is missing."))
        };
        Ok(Self {
            data: absolute(data, "The server's folder")?,
            server: absolute(server, "The server")?,
            sfu: absolute(sfu, "The video server")?,
            tailscale,
            embedded,
            peer_port,
            lan,
        })
    }

    fn launch(self) -> Outcome<()> {
        // Records and logs of a server are for its owner only.
        // SAFETY: sets a number of this process, before it has other threads.
        unsafe { libc::umask(0o077) };
        for program in [&self.server, &self.sfu] {
            if !program.is_file() {
                return Err(format!("A part of Relay is missing: {}", program.display()));
            }
        }
        crate::local_host::safe_folder(&self.data).map_err(|_| "The server's folder cannot be used.")?;
        if let Some(address) = self.tailscale {
            tailscale_has(address)?;
        }
        let shared = self.tailscale.is_some() || self.embedded.is_some();
        if shared && !self.data.join("relay.sqlite3").is_file() {
            return Err("Create the server and its owner locally before enabling private hosting.".into());
        }
        if let Some(answer) = already_running(&self.data) {
            if shared || self.lan {
                return Err("A Relay server is already running in this folder. Stop it before changing its connection.".into());
            }
            if answer["rtc_enabled"] != true {
                return Err("A server without calls is already running in this folder. Stop it, then start it again.".into());
            }
            println!("Relay already running");
            return Ok(());
        }
        if shared || self.lan {
            self.owner_ready()?;
        }
        let logs = self.data.join("logs");
        std::fs::create_dir_all(&logs)
            .and_then(|()| std::fs::set_permissions(&self.data, std::fs::Permissions::from_mode(0o700)))
            .map_err(|_| "Relay cannot write in the server's folder.")?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.data.join("stack-launch.lock"))
            .map_err(|_| "Relay cannot write in the server's folder.")?;
        // SAFETY: the file is open for as long as the lock is held.
        if unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&lock), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err("Your server is already being started.".into());
        }
        stop_leftover(&self.data.join("sfu-instance.json"));
        self.free_ports()?;
        let mut started = Started::default();
        self.start(&logs, &mut started)?;
        started.done = true;
        println!("Relay ready with native video at http://127.0.0.1:{PORT}");
        Ok(())
    }

    /// The server looks at its own stopped data and says whether it has an
    /// owner. A newer Relay may first have to bring the data up to date.
    fn owner_ready(&self) -> Outcome<()> {
        let ask = || {
            let output = Command::new(&self.server)
                .arg("--public-hosting-status")
                .arg("--data")
                .arg(&self.data)
                .stdin(Stdio::null())
                .output()
                .ok()?;
            let answer: Value = serde_json::from_slice(&output.stdout).ok()?;
            Some((output.status.success(), answer))
        };
        let mut answer = ask();
        if let Some((false, said)) = &answer {
            if matches!(said["error_code"].as_str(), Some("community_busy" | "schema_update_required")) {
                let _ = Command::new(&self.server)
                    .arg("--migrate-only")
                    .arg("--data")
                    .arg(&self.data)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .status();
                answer = ask();
            }
        }
        match answer {
            Some((true, said))
                if said["ready"] == true && said["owner_initialized"] == true && said["server_id"].is_string() =>
            {
                Ok(())
            }
            Some((true, _)) => Err("The local server owner has not been initialized.".into()),
            _ => Err("The saved local server could not be prepared. Close any other Relay host using this data folder, then retry. Existing data was kept.".into()),
        }
    }

    fn free_ports(&self) -> Outcome<()> {
        if busy(SFU_PORT) || busy(SFU_TCP_PORT) {
            // A video server of this same folder can outlive a crash without a
            // record. It names this folder's private file in its command line.
            let marker = self.data.join("livekit.yaml");
            for pid in processes() {
                if runs(pid, &self.sfu) && arguments_of(pid).iter().any(|word| Path::new(word) == marker) {
                    end(pid);
                }
            }
            let until = Instant::now() + Duration::from_secs(5);
            while (busy(SFU_PORT) || busy(SFU_TCP_PORT)) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        for port in [PORT, SFU_PORT, SFU_TCP_PORT] {
            if busy(port) {
                return Err(format!("Another program on this PC uses port {port}, which Relay needs to run your server. Close that program, or restart the PC, then try again."));
            }
        }
        Ok(())
    }

    fn start(&self, logs: &Path, started: &mut Started) -> Outcome<()> {
        let word = || uuid::Uuid::new_v4().simple().to_string();
        let stack_id = word();
        let key = format!("relay{}", word());
        let secret = word() + &word();
        let settings = self.data.join("livekit.yaml");
        write_private(&settings, video_settings(&key, &secret, self.tailscale, self.embedded).as_bytes())?;

        let log = |name: &str| {
            File::create(logs.join(name)).map_err(|_| "Relay cannot write the server's log.".to_owned())
        };
        let mut video = Command::new(&self.sfu);
        video.arg("--config").arg(&settings);
        video.stdout(log("livekit.stdout.log")?).stderr(log("livekit.stderr.log")?);
        let video = started.add(video, "The video server cannot be started.")?;
        let client = client()?;
        let until = Instant::now() + Duration::from_secs(45);
        while client.get(format!("http://127.0.0.1:{SFU_PORT}/")).send().is_err() {
            started.alive(video, "The video server ended at once. Read livekit.stderr.log.")?;
            pause(until, "The video server did not become ready.")?;
        }
        let (video_pid, video_time) = started.identity(video)?;
        write_private(
            &self.data.join("sfu-instance.json"),
            json!({"pid":video_pid,"exe":self.sfu,"started_at":video_time,"config":settings,"port":SFU_PORT,"stack_id":stack_id})
                .to_string()
                .as_bytes(),
        )?;

        let address = self.tailscale.or(self.embedded).unwrap_or(Ipv4Addr::LOCALHOST);
        let mut server = Command::new(&self.server);
        server
            .args(["--bind", "127.0.0.1", "--name", "Relay House", "--port"])
            .arg(PORT.to_string())
            .arg("--udp-port")
            .arg(UDP_PORT.to_string())
            .arg("--data")
            .arg(&self.data)
            .env("RELAY_RTC_URL", format!("ws://{address}:{PORT}"))
            .env("RELAY_RTC_API_URL", format!("http://127.0.0.1:{SFU_PORT}"))
            .env("RELAY_RTC_API_KEY", &key)
            .env("RELAY_RTC_API_SECRET", &secret);
        if self.lan {
            server.args(["--lan-discovery", "--lan-pairing-only"]);
        }
        if let Some(address) = self.tailscale {
            server.arg("--tailscale-bind").arg(address.to_string());
        }
        if self.embedded.is_some() {
            server.arg("--network-peer-port").arg(self.peer_port.to_string());
        }
        server.stdout(log("server.stdout.log")?).stderr(log("server.stderr.log")?);
        let server = started.add(server, "The server cannot be started.")?;
        // The first start of a new version upgrades the database before it answers.
        let until = Instant::now() + Duration::from_secs(120);
        let (server_pid, server_time) = started.identity(server)?;
        let health = loop {
            if let Some(health) = health(&client).filter(|health| {
                health["pid"].as_u64() == Some(server_pid.into())
                    && health["managed_instance"] == true
                    && health["instance_id"].is_string()
            }) {
                break health;
            }
            started.alive(server, "The server ended at once. Read server.stderr.log.")?;
            pause(until, "The server did not become ready.")?;
        };

        let runtime = crate::local_host::read_record(&self.data.join("server-runtime.json"))
            .ok()
            .filter(|runtime| {
                runtime["server_id"] == health["server_id"]
                    && runtime["instance_id"] == health["instance_id"]
                    && runtime["pid"].as_u64() == Some(server_pid.into())
            })
            .unwrap_or_default();
        let mode = match (self.embedded, self.tailscale) {
            (Some(_), _) => "embedded",
            (_, Some(_)) => "tailscale",
            _ => "local",
        };
        let mut stack = json!({
            "stack_id": stack_id, "server_id": health["server_id"], "instance_id": health["instance_id"],
            "relay_pid": server_pid, "relay_exe": self.server, "relay_started_at": server_time,
            "sfu_pid": video_pid, "sfu_exe": self.sfu, "sfu_started_at": video_time,
            "public_mode": false, "tailscale_mode": self.tailscale.is_some(), "hosting_mode": mode,
            "advertised_url": format!("http://{address}:{PORT}"),
            "lan_discovery": runtime["lan_discovery"], "lan_pairing_port": runtime["lan_pairing_port"],
        });
        if let Some(address) = self.tailscale {
            stack["tailscale_ipv4"] = json!(address);
            stack["tailscale_url"] = json!(format!("http://{address}:{PORT}"));
        }
        if let Some(address) = self.embedded {
            stack["embedded_ipv4"] = json!(address);
            stack["network_peer_port"] = json!(self.peer_port);
        }
        write_private(&self.data.join("stack-instance.json"), stack.to_string().as_bytes())?;

        let mut supervisor = Command::new("/proc/self/exe");
        supervisor.arg0("relay").arg(SUPERVISE).arg(&self.data);
        supervisor.stdout(log("stack.stdout.log")?).stderr(log("stack.stderr.log")?);
        let supervisor = started.add(supervisor, "The server's supervisor cannot be started.")?;
        let (pid, time) = started.identity(supervisor)?;
        write_private(
            &self.data.join("stack-supervisor.json"),
            json!({"pid":pid,"started_at":time,"relay_pid":server_pid,"stack_id":stack_id}).to_string().as_bytes(),
        )
    }
}

fn video_settings(key: &str, secret: &str, tailscale: Option<Ipv4Addr>, embedded: Option<Ipv4Addr>) -> String {
    let address = tailscale.or(embedded).unwrap_or(Ipv4Addr::LOCALHOST);
    let filter = match (tailscale, embedded) {
        (Some(address), _) => format!("  enable_loopback_candidate: true\n  ips:\n    includes:\n      - {address}/32\n      - 127.0.0.0/8\n"),
        (_, Some(_)) => "  enable_loopback_candidate: true\n  use_ice_lite: true\n  ips:\n    includes:\n      - 127.0.0.0/8\n".into(),
        _ => String::new(),
    };
    format!("port: {SFU_PORT}\nbind_addresses: [\"127.0.0.1\"]\nrtc:\n  tcp_port: {SFU_TCP_PORT}\n  udp_port: {SFU_UDP_PORT}\n  use_external_ip: false\n  node_ip: {address}\n{filter}keys:\n  {key}: {secret}\nlogging:\n  level: error\n")
}

/// What this launch has started. All of it ends again if the launch fails.
#[derive(Default)]
struct Started {
    children: Vec<Child>,
    done: bool,
}

impl Started {
    fn add(&mut self, mut command: Command, refusal: &str) -> Outcome<usize> {
        // A group of its own: closing the terminal Relay was started from does
        // not end a server other people are using.
        // SAFETY: setsid is allowed between fork and exec.
        unsafe {
            command.pre_exec(|| {
                libc::setsid();
                Ok(())
            })
        };
        let child = command.stdin(Stdio::null()).spawn().map_err(|_| refusal.to_owned())?;
        self.children.push(child);
        Ok(self.children.len() - 1)
    }

    fn alive(&mut self, index: usize, ended: &str) -> Outcome<()> {
        match self.children[index].try_wait() {
            Ok(None) => Ok(()),
            _ => Err(ended.into()),
        }
    }

    fn identity(&self, index: usize) -> Outcome<(u32, String)> {
        let pid = self.children[index].id();
        let time = started_at(pid).ok_or("A part of the server ended at once.")?;
        Ok((pid, time))
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        if self.done {
            return;
        }
        for child in self.children.iter_mut().rev() {
            end(child.id());
            let until = Instant::now() + Duration::from_secs(5);
            while matches!(child.try_wait(), Ok(None)) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(50));
            }
            if matches!(child.try_wait(), Ok(None)) {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

fn pause(until: Instant, late: &str) -> Outcome<()> {
    if Instant::now() >= until {
        return Err(late.into());
    }
    std::thread::sleep(Duration::from_millis(100));
    Ok(())
}

fn write_private(path: &Path, bytes: &[u8]) -> Outcome<()> {
    use std::io::Write;
    let temporary = path.with_extension("new");
    let _ = std::fs::remove_file(&temporary);
    File::options()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&temporary)
        .and_then(|mut file| file.write_all(bytes))
        .and_then(|()| std::fs::rename(&temporary, path))
        .map_err(|_| "Relay cannot write in the server's folder.".into())
}

fn client() -> Outcome<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(1))
        .build()
        .map_err(|_| "Relay cannot ask its own server.".into())
}

fn health(client: &reqwest::blocking::Client) -> Option<Value> {
    let answer = client.get(format!("http://127.0.0.1:{PORT}/api/health")).send().ok()?;
    answer.status().is_success().then(|| answer.json().ok()).flatten()
}

fn already_running(data: &Path) -> Option<Value> {
    let managed = crate::local_host::read_record(&data.join("managed-instance.json")).ok()?;
    let health = health(&client().ok()?)?;
    ["instance_id", "server_id", "pid"]
        .iter()
        .all(|name| !health[*name].is_null() && health[*name] == managed[*name])
        .then_some(health)
}

fn busy(port: u16) -> bool {
    TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_millis(300)).is_ok()
        || matches!(std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)),
            Err(error) if error.kind() == std::io::ErrorKind::AddrInUse)
}

/// Only this PC's own addresses in a connected Tailscale count.
fn tailscale_has(address: Ipv4Addr) -> Outcome<()> {
    let output = Command::new("tailscale")
        .args(["status", "--json", "--peers=false"])
        .stdin(Stdio::null())
        .output()
        .map_err(|_| "Install Tailscale on this PC and connect it before using private hosting.")?;
    let status: Value = serde_json::from_slice(&output.stdout).unwrap_or_default();
    if status["BackendState"] != "Running" {
        return Err("Tailscale is not connected. Sign in and connect Tailscale before hosting.".into());
    }
    let own = status["TailscaleIPs"].as_array().is_some_and(|own| own.contains(&json!(address)));
    own.then_some(()).ok_or_else(|| "The selected Tailscale address does not belong to this connected PC.".into())
}

fn processes() -> Vec<u32> {
    std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
        .collect()
}

fn arguments_of(pid: u32) -> Vec<OsString> {
    use std::os::unix::ffi::OsStringExt;
    let bytes = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    bytes.split(|byte| *byte == 0).map(|word| OsString::from_vec(word.to_vec())).collect()
}

/// Whether the process is this program, also when an update has replaced the
/// file since the process started.
fn runs(pid: u32, program: &Path) -> bool {
    let Ok(running) = std::fs::read_link(format!("/proc/{pid}/exe")) else {
        return false;
    };
    let program = program.canonicalize().unwrap_or_else(|_| program.to_owned());
    let text = running.to_string_lossy();
    Path::new(text.strip_suffix(" (deleted)").unwrap_or(&text)) == program
}

/// When a process started, as the system counts it. With its number this says
/// for certain that it is still the same process.
fn started_at(pid: u32) -> Option<String> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The name in brackets can hold spaces and brackets of its own.
    let mut fields = stat.rsplit_once(')')?.1.split_whitespace();
    let state = fields.next()?;
    let ticks = fields.nth(18)?;
    let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
    (state != "Z").then(|| format!("{}/{ticks}", boot.trim()))
}

fn end(pid: u32) {
    if let Ok(pid) = i32::try_from(pid) {
        // SAFETY: asks one process to end.
        unsafe { libc::kill(pid, libc::SIGTERM) };
    }
}

/// The process of a record, only while it certainly is the recorded one.
struct Recorded {
    pid: u32,
    exe: PathBuf,
    time: String,
}

impl Recorded {
    fn read(record: &Value, pid: &str, exe: &str, time: &str) -> Option<Self> {
        Some(Self {
            pid: record[pid].as_u64()?.try_into().ok()?,
            exe: record[exe].as_str()?.into(),
            time: record[time].as_str()?.into(),
        })
    }

    fn alive(&self) -> bool {
        started_at(self.pid).is_some_and(|time| time == self.time) && runs(self.pid, &self.exe)
    }

    fn stop(&self) {
        if !self.alive() {
            return;
        }
        end(self.pid);
        let until = Instant::now() + Duration::from_secs(5);
        while self.alive() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
        }
        if self.alive() {
            // SAFETY: the check above says that this is still the same process.
            unsafe { libc::kill(self.pid as i32, libc::SIGKILL) };
        }
    }
}

fn stop_leftover(record: &Path) {
    if let Some(old) = crate::local_host::read_record(record)
        .ok()
        .and_then(|value| Recorded::read(&value, "pid", "exe", "started_at"))
    {
        old.stop();
    }
    let _ = std::fs::remove_file(record);
}

/// Stays while the server runs. The server and its video server end together,
/// and their records go away last.
fn supervise(data: &Path) -> Outcome<()> {
    let path = data.join("stack-instance.json");
    let record = crate::local_host::read_record(&path).map_err(|_| "The server's record cannot be read.")?;
    let read = |pid, exe, time| Recorded::read(&record, pid, exe, time).ok_or("The server's record is not whole.");
    let server = read("relay_pid", "relay_exe", "relay_started_at")?;
    let video = read("sfu_pid", "sfu_exe", "sfu_started_at")?;
    let mut last_call = None;
    while server.alive() {
        match last_call {
            None if !video.alive() => {
                last_call = Some(Instant::now() + Duration::from_secs(15));
                let asked = Command::new(&server.exe)
                    .arg("--data")
                    .arg(data)
                    .arg("--stop")
                    .stdin(Stdio::null())
                    .status();
                if !asked.is_ok_and(|status| status.success()) {
                    server.stop();
                }
            }
            Some(until) if Instant::now() > until => server.stop(),
            _ => {}
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    video.stop();
    // A newer launch may already have written a new stack; its records stay.
    for path in [path, data.join("sfu-instance.json"), data.join("stack-supervisor.json")] {
        let same = crate::local_host::read_record(&path).is_ok_and(|now| now["stack_id"] == record["stack_id"]);
        if same {
            let _ = std::fs::remove_file(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(words: &[&str]) -> Vec<OsString> {
        words.iter().map(OsString::from).collect()
    }

    #[test]
    fn only_private_addresses_and_one_connection_are_taken() {
        let base = ["-DataDirectory", "/d", "-ServerBinary", "/s", "-SfuBinary", "/v"];
        let with = |more: &[&str]| Plan::read(&words(&[&base[..], more].concat()));
        assert!(with(&[]).is_ok());
        assert!(with(&["-EmbeddedIPv4", "100.64.0.2", "-NetworkPeerPort", "5000", "-LanDiscovery"]).is_ok());
        assert!(with(&["-EmbeddedIPv4", "192.168.1.2"]).is_err());
        assert!(with(&["-EmbeddedIPv4", "100.64.0.2", "-TailscaleIPv4", "100.64.0.3"]).is_err());
        assert!(with(&["-EmbeddedIPv4", "100.64.0.2", "-NetworkPeerPort", "4580"]).is_err());
        assert!(Plan::read(&words(&["-DataDirectory", "d"])).is_err());
    }

    #[test]
    fn a_process_is_known_by_its_number_its_start_and_its_program() {
        let own = std::env::current_exe().unwrap();
        let mut known = Recorded { pid: std::process::id(), exe: own, time: started_at(std::process::id()).unwrap() };
        assert!(known.alive());
        known.time.push('0');
        assert!(!known.alive(), "a later process with the same number");
        known.time.pop();
        known.exe = "/bin/sh".into();
        assert!(!known.alive(), "another program");
    }
}
