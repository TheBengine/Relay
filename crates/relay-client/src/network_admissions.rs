//! Lets new people into the keys of every conversation this device manages, not
//! only of the one on the screen, and of every community that is open.
//!
//! Only a conversation's key manager can add a device. This looks for devices
//! that wait, on a thread of its own and with public information alone; the
//! change itself is the ordinary `prepare_crypto_conversation` on the worker,
//! with the same trust rules as when somebody opens the conversation.
use super::*;
use relay_crypto::Identity;
use std::collections::VecDeque;
use std::hash::{Hash, Hasher};

/// Something changed in who is here or what they may read. A new device puts
/// its key packages on the server right after it is announced.
const AFTER_CHANGE: Duration = Duration::from_secs(1);
const FIRST: Duration = Duration::from_secs(2);
/// A community that is not in use opens its keys a while after the start.
const FIRST_UNOPENED: Duration = Duration::from_secs(10);
const SECOND: Duration = Duration::from_secs(30);
/// Events carry the news; this is for one that got lost.
const REGULARLY: Duration = Duration::from_secs(600);
const RETRY: Duration = Duration::from_secs(15);
/// After this long an attempt that changed nothing is made once more.
const FORGET_ATTEMPTS: Duration = Duration::from_secs(1800);
const ATTEMPTS: u8 = 3;
/// Fewer unused key packages than this are filled up again.
const PACKAGES: u32 = 8;
const TIMEOUT: Duration = Duration::from_secs(5);
const PASS: Duration = Duration::from_secs(60);

/// Put in a connection's inbox in place of the server events below.
pub(super) const CHANGED: &str = "relay-admissions";

pub(super) fn concerns(kind: &str) -> bool {
    matches!(kind, "e2ee-device" | "members" | "channels" | "refresh")
}

struct Attempt {
    waiting: String,
    count: u8,
    at: Instant,
}

/// Belongs to one signed-in connection.
#[derive(Default)]
pub(super) struct Admissions {
    next: Option<Instant>,
    running: bool,
    /// Ask about every conversation, whether or not the devices changed.
    everything: bool,
    asked_everything: Option<Instant>,
    passes: u32,
    failures: u32,
    without_package: u32,
    devices: Option<u64>,
    due: VecDeque<(Target, String)>,
    attempts: HashMap<Target, Attempt>,
}

impl Admissions {
    fn soon(&mut self, delay: Duration) {
        let at = Instant::now() + delay;
        self.next = Some(self.next.map_or(at, |next| next.min(at)));
    }

    pub(super) fn changed(&mut self) {
        self.everything = true;
        self.without_package = 0;
        self.soon(AFTER_CHANGE);
    }

    /// The person decided about somebody's code: try again what was held.
    pub(super) fn decided(&mut self) {
        self.attempts.clear();
        self.changed();
    }

    pub(super) fn news(&mut self, event: &Event) {
        // A device that starts again is announced too. One small question
        // tells whether it is new.
        if event.user_id.as_deref() == Some("e2ee-device") {
            self.without_package = 0;
            self.soon(AFTER_CHANGE);
        } else {
            self.changed();
        }
    }

    fn worth_trying(&mut self, target: &Target, waiting: &str) -> bool {
        self.attempts
            .retain(|_, attempt| attempt.at.elapsed() < FORGET_ATTEMPTS);
        self.attempts
            .get(target)
            .is_none_or(|a| a.waiting != waiting || a.count < ATTEMPTS)
    }

    /// A conversation whose keys were prepared and that still waits for the
    /// same devices is held for a reason, for example a verified person's new
    /// code.
    fn tried(&mut self, target: Target, waiting: String, worked: bool) {
        let before = self
            .attempts
            .get(&target)
            .filter(|a| a.waiting == waiting)
            .map_or(0, |a| a.count);
        let count = if worked { ATTEMPTS } else { before + 1 };
        if !worked && count < ATTEMPTS {
            self.everything = true;
            self.soon(RETRY);
        }
        self.attempts.insert(target, Attempt { waiting, count, at: Instant::now() });
    }
}

/// One marker per kind of news, whatever else happens in the community.
pub(super) fn note_event(inbox: &mut VecDeque<Event>, event: &Event) {
    let device = event.kind == "e2ee-device";
    let marker = Event {
        kind: CHANGED.into(),
        user_id: device.then(|| "e2ee-device".into()),
        channel_id: None,
        recipient_id: None,
        typing: None,
        expires_at_ms: None,
        kbit: None,
    };
    if !inbox
        .iter()
        .any(|old| old.kind == CHANGED && old.user_id == marker.user_id)
    {
        inbox.push_back(marker);
    }
}

struct Group {
    target: Target,
    group: String,
    cursor: u64,
    manager: Identity,
    members: Vec<Identity>,
}

pub(super) struct Pass {
    origin: CommandOrigin,
    token: String,
    everything: bool,
    result: Result<Found, String>,
}

struct Found {
    devices: Option<u64>,
    waiting: Vec<(Target, String)>,
    without_package: bool,
    /// Of this device's own stock; `None` before it is registered.
    unused_packages: Option<u32>,
}

struct Ask {
    http: Client,
    url: String,
    token: String,
    own: Option<Identity>,
    groups: Vec<Group>,
    everything: bool,
    devices: Option<u64>,
}

impl Ask {
    fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<Option<T>, String> {
        let response = self
            .http
            .get(crate::embedded_network::endpoint(&format!("{}{path}", self.url)))
            .bearer_auth(&self.token)
            .query(query)
            .timeout(TIMEOUT)
            .send()
            .map_err(network_error)?;
        // No access any more, a deleted channel, or too many devices to list.
        if matches!(response.status().as_u16(), 403 | 404 | 409) {
            return Ok(None);
        }
        read_json(checked(response)?, 8 * 1024 * 1024).map(Some)
    }

    fn run(self) -> Result<Found, String> {
        let until = Instant::now() + PASS;
        let listed: Option<Vec<CryptoDevice>> = self.get("/api/e2ee/directory", &[])?;
        let devices = listed.as_ref().map(|list| {
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            for d in list {
                (&d.user_id, &d.device_id, &d.identity).hash(&mut hasher);
            }
            hasher.finish()
        });
        let mut found = Found {
            devices,
            waiting: Vec::new(),
            without_package: false,
            unused_packages: None,
        };
        let Some(own) = &self.own else {
            return Ok(found);
        };
        found.unused_packages = self
            .get::<CryptoKeyPackageStatus>(
                "/api/e2ee/key-packages",
                &[("device_id", own.device_id.clone())],
            )?
            .map(|status| status.unused);
        if !self.everything && devices.is_some() && devices == self.devices {
            return Ok(found);
        }
        for group in &self.groups {
            // Somebody else's conversation concerns this device only when its
            // key manager is gone.
            if group.manager != *own
                && listed.as_ref().is_some_and(|list| {
                    list.iter().any(|d| {
                        d.device_id == group.manager.device_id && d.user_id == group.manager.user_id
                    })
                })
            {
                continue;
            }
            if Instant::now() >= until {
                return Err("The conversations are still being checked.".into());
            }
            let target = match &group.target {
                Target::Channel(id) => ("channel_id", id.clone()),
                Target::Direct(id) => ("peer_id", id.clone()),
            };
            let query = [
                target,
                ("device_id", own.device_id.clone()),
                ("after", group.cursor.to_string()),
            ];
            let Some(context) = self.get::<CryptoContext>("/api/e2ee/context", &query)? else {
                continue;
            };
            if context.group_id.as_deref() != Some(&group.group) || context.devices.len() > 256 {
                continue;
            }
            let (waiting, without_package) = waiting(own, group, &context.devices);
            found.without_package |= without_package;
            if let Some(waiting) = waiting {
                found.waiting.push((group.target.clone(), waiting));
            }
        }
        Ok(found)
    }
}

/// Names the devices this device has to let in or remove, and whether one of
/// them has no key package on the server yet.
fn waiting(own: &Identity, group: &Group, devices: &[CryptoDevice]) -> (Option<String>, bool) {
    let listed = |member: &Identity| {
        devices
            .iter()
            .any(|d| d.device_id == member.device_id && d.user_id == member.user_id)
    };
    let manager = if listed(&group.manager) {
        Some(&group.manager)
    } else {
        group.members.iter().find(|member| listed(member))
    };
    if manager != Some(own) {
        return (None, false);
    }
    let mut names = Vec::new();
    let mut without_package = false;
    for device in devices {
        let inside = group
            .members
            .iter()
            .any(|m| m.device_id == device.device_id && m.user_id == device.user_id);
        if inside {
            continue;
        }
        if device.key_package.is_empty() {
            without_package = true;
        } else {
            names.push(format!("+{}", device.device_id));
        }
    }
    names.extend(
        group
            .members
            .iter()
            .filter(|member| !listed(member))
            .map(|member| format!("-{}", member.device_id)),
    );
    names.sort_unstable();
    ((!names.is_empty()).then(|| names.join(" ")), without_package)
}

/// The text conversations whose keys this device has.
fn groups(c: &Connection) -> Vec<Group> {
    let Some(crypto) = c.crypto.as_ref() else {
        return Vec::new();
    };
    let device = &crypto.device;
    let channel = format!("{}/channel/", c.server_id);
    let direct = format!("{}/dm/", c.server_id);
    let own_user = &c.session.user.id;
    device
        .scopes()
        .into_iter()
        .filter_map(|scope| {
            let target = if let Some(id) = scope.strip_prefix(&channel) {
                // A voice room's keys belong to the people in it at the time.
                if !c.chat.has_text_channel(id) || c.voice_channel.as_deref() == Some(id) {
                    return None;
                }
                Target::Channel(id.into())
            } else {
                let (left, right) = scope.strip_prefix(&direct)?.split_once('/')?;
                Target::Direct(if left == own_user { right } else { left }.into())
            };
            if !device.is_active(&scope).ok()? {
                return None;
            }
            let state = device.group_state(&scope)?;
            Some(Group {
                target,
                group: state.group_id.clone(),
                cursor: crypto.cursor(&scope),
                manager: state.controller.clone(),
                members: device.member_identities_for_update(&scope).ok()?,
            })
        })
        .collect()
}

fn takes_part(c: &Connection) -> bool {
    c.protocol_version >= API_PROTOCOL_VERSION
        && c.chat.supports("e2ee_mls_v1")
        && !c.chat.plain_allowed()
        && !c.chat.host_paused
}

impl Worker {
    /// Runs `work` for a community that is open but not in use. Nothing it
    /// says about encryption may reach the page, which would take it for the
    /// community in use.
    fn for_community<T>(&mut self, url: &str, work: impl FnOnce(&mut Self) -> T) -> Option<T> {
        if self.connection.as_ref().is_some_and(|c| c.url == url) {
            return Some(work(self));
        }
        let SavedConnection { connection, stop, dirty } = self.saved_connections.remove(url)?;
        let in_use = self.connection.replace(connection);
        let quiet = std::mem::replace(&mut self.call_switch_preflight, true);
        let result = work(self);
        self.call_switch_preflight = quiet;
        if let Some(connection) = std::mem::replace(&mut self.connection, in_use) {
            self.saved_connections
                .insert(url.into(), SavedConnection { connection, stop, dirty });
        }
        Some(result)
    }

    /// When this community needs `poll_admissions` next.
    fn admissions_at(&self, c: &Connection, in_use: bool, now: Instant) -> Option<Instant> {
        let free = if in_use {
            self.status != Some(ConnectionStatus::SignInRequired)
        } else {
            // A catch-up that is under way expects the keys as it left them.
            !self.background_jobs.contains_key(&c.url)
        };
        if !free || !takes_part(c) || c.admissions.running {
            return None;
        }
        if !c.admissions.due.is_empty() {
            return Some(now);
        }
        c.admissions.next
    }

    pub(super) fn next_admissions(&self, now: Instant) -> Option<Instant> {
        let in_use = self.connection.iter().map(|c| (c, true));
        let others = self.saved_connections.values().map(|s| (&s.connection, false));
        in_use
            .chain(others)
            .filter_map(|(c, in_use)| self.admissions_at(c, in_use, now))
            .min()
    }

    /// At most one conversation, or the start of one look, per turn.
    pub(super) fn poll_admissions(&mut self) {
        while let Ok(pass) = self.admission_results.try_recv() {
            self.finish_admission_pass(pass);
        }
        for saved in self.saved_connections.values_mut() {
            let c = &mut saved.connection;
            let mut news = Vec::new();
            c.chat
                .events
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .retain(|event| {
                    let ours = event.kind == CHANGED;
                    if ours {
                        news.push(event.clone());
                    }
                    !ours
                });
            for event in news {
                c.admissions.news(&event);
            }
        }
        let others = self.saved_connections.values_mut().map(|s| &mut s.connection);
        for c in self.connection.iter_mut().chain(others) {
            let a = &mut c.admissions;
            if a.next.is_none() && !a.running && a.passes == 0 {
                a.everything = true;
                a.soon(if c.crypto_registered { FIRST } else { FIRST_UNOPENED });
            }
        }
        let now = Instant::now();
        let in_use = self.connection.iter().map(|c| (c, true));
        let others = self.saved_connections.values().map(|s| (&s.connection, false));
        let Some(url) = in_use
            .chain(others)
            .filter_map(|(c, in_use)| Some((self.admissions_at(c, in_use, now)?, &c.url)))
            .filter(|(at, _)| *at <= now)
            .min_by_key(|(at, _)| *at)
            .map(|(_, url)| url.clone())
        else {
            return;
        };
        let due = self
            .open_connection(&url)
            .and_then(|c| c.admissions.due.pop_front());
        match due {
            Some((target, waiting)) => self.admit(&url, target, waiting),
            None => self.begin_admission_pass(&url),
        }
    }

    fn open_connection(&mut self, url: &str) -> Option<&mut Connection> {
        if self.connection.as_ref().is_some_and(|c| c.url == url) {
            self.connection.as_mut()
        } else {
            self.saved_connections.get_mut(url).map(|s| &mut s.connection)
        }
    }

    fn admit(&mut self, url: &str, target: Target, waiting: String) {
        let worked = self.for_community(url, |worker| {
            // Only a send of the person's own reports what it waits for.
            let wait = worker.send_wait.take();
            let result = worker.prepare_crypto_conversation(&target);
            worker.send_wait = wait;
            worker.publish_crypto_status();
            result.is_ok()
        });
        if let (Some(worked), Some(c)) = (worked, self.open_connection(url)) {
            c.admissions.tried(target, waiting, worked);
        }
    }

    fn begin_admission_pass(&mut self, url: &str) {
        let http = self.http.clone();
        let done = self.admission_done.clone();
        let Some(c) = self.open_connection(url) else {
            return;
        };
        let own = c
            .crypto
            .as_ref()
            .filter(|_| c.crypto_registered)
            .map(|crypto| crypto.device.identity().clone());
        let a = &mut c.admissions;
        a.everything |= a.asked_everything.is_none_or(|at| at.elapsed() + SECOND >= REGULARLY);
        let everything = std::mem::take(&mut a.everything);
        a.running = true;
        a.next = None;
        let devices = a.devices;
        let origin = CommandOrigin::from(&*c);
        let token = c.session.token.clone();
        let ask = Ask {
            http,
            url: c.url.clone(),
            token: token.clone(),
            own,
            groups: groups(c),
            everything,
            devices,
        };
        let started = std::thread::Builder::new()
            .name("relay-admissions".into())
            .spawn(move || {
                let result = ask.run();
                let _ = done.send(Pass { origin, token, everything, result });
            });
        if started.is_err() {
            c.admissions.running = false;
            c.admissions.everything |= everything;
            c.admissions.soon(REGULARLY);
        }
    }

    fn finish_admission_pass(&mut self, pass: Pass) {
        let Pass { origin, token, everything, result } = pass;
        let url = origin.url.clone();
        let Some(c) = self
            .open_connection(&url)
            .filter(|c| CommandOrigin::from(&**c) == origin && c.session.token == token)
        else {
            return;
        };
        let a = &mut c.admissions;
        a.running = false;
        let found = match result {
            Ok(found) => found,
            Err(_) => {
                a.everything |= everything;
                a.failures = (a.failures + 1).min(5);
                a.soon((RETRY * (1 << a.failures)).min(REGULARLY));
                return;
            }
        };
        a.failures = 0;
        if !c.crypto_registered {
            // The server answers, so opening the keys does not hold up the
            // community in use.
            let opened = self.for_community(&url, |worker| worker.ensure_crypto().is_ok());
            if let Some(c) = self.open_connection(&url) {
                c.admissions.passes += 1;
                c.admissions.everything = true;
                c.admissions.soon(if opened == Some(true) { Duration::ZERO } else { REGULARLY });
            }
            return;
        }
        a.passes += 1;
        a.devices = found.devices;
        if everything {
            a.asked_everything = Some(Instant::now());
        }
        for (target, waiting) in found.waiting {
            if a.worth_trying(&target, &waiting) {
                a.due.push_back((target, waiting));
            }
        }
        if found.without_package && a.without_package < 6 {
            a.without_package += 1;
            a.everything = true;
            a.soon(Duration::from_secs(5 << a.without_package));
        }
        a.soon(if a.passes <= 2 { SECOND } else { REGULARLY });
        if found.unused_packages.is_some_and(|unused| unused < PACKAGES) {
            // Every conversation that lets this device in uses one up.
            self.for_community(&url, |worker| worker.publish_crypto_pool().is_ok());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(name: &str) -> Identity {
        Identity {
            server_id: "server".into(),
            user_id: format!("user-{name}"),
            device_id: name.into(),
        }
    }

    fn device(name: &str, package: &str) -> CryptoDevice {
        CryptoDevice {
            user_id: format!("user-{name}"),
            device_id: name.into(),
            identity: "0".repeat(64),
            key_package: package.into(),
            invite_attestation: None,
        }
    }

    fn group(manager: &str, members: &[&str]) -> Group {
        Group {
            target: Target::Channel("channel".into()),
            group: "group".into(),
            cursor: 0,
            manager: identity(manager),
            members: members.iter().map(|m| identity(m)).collect(),
        }
    }

    #[test]
    fn only_the_key_manager_acts_and_the_next_member_when_it_is_gone() {
        let all = [device("a", "x"), device("b", "x"), device("new", "x")];
        let group = group("a", &["a", "b"]);
        assert_eq!(waiting(&identity("a"), &group, &all), (Some("+new".into()), false));
        assert_eq!(waiting(&identity("b"), &group, &all), (None, false));
        let left = [device("b", "x"), device("new", "")];
        assert_eq!(waiting(&identity("b"), &group, &left), (Some("-a".into()), true));
        let complete = [device("a", ""), device("b", "")];
        assert_eq!(waiting(&identity("a"), &group, &complete), (None, false));
    }

    #[test]
    fn a_held_device_is_not_tried_again_and_again() {
        let target = Target::Channel("channel".into());
        let mut a = Admissions::default();
        assert!(a.worth_trying(&target, "+x"));
        a.tried(target.clone(), "+x".into(), true);
        assert!(!a.worth_trying(&target, "+x"));
        assert!(a.worth_trying(&target, "+x +y"));
        a.decided();
        for _ in 0..ATTEMPTS {
            assert!(a.worth_trying(&target, "+x"));
            a.tried(target.clone(), "+x".into(), false);
        }
        assert!(!a.worth_trying(&target, "+x"));
    }

    #[test]
    fn news_is_kept_once_per_kind() {
        let mut inbox = VecDeque::new();
        let event = |kind: &str| Event {
            kind: kind.into(),
            channel_id: None,
            user_id: Some("someone".into()),
            recipient_id: None,
            typing: None,
            expires_at_ms: None,
            kbit: None,
        };
        for kind in ["members", "e2ee-device", "channels", "e2ee-device"] {
            assert!(concerns(kind));
            note_event(&mut inbox, &event(kind));
        }
        assert_eq!(inbox.len(), 2);
        assert!(!concerns("messages"));
    }
}
