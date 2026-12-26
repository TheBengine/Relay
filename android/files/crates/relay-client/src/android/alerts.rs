//! Notifications while Relay's window is away. The page decides while it is in
//! front (`people.notify`); away from there Android may have ended it, so the
//! core decides itself, by the same rules (`alert_rules.rs`).
//!
//! All of it runs on the bridge's thread. What the app reports comes in from
//! others and waits in a lock.
#[path = "alert_rules.rs"]
mod alert_rules;

use super::{messaging, people, Area, Core};
use crate::android::{tell, way};
use crate::network::{Target, Update};
use crate::web_shell::window::focused;
use alert_rules::Place;
use relay_fluxer_bridge::people as rules;
use relay_protocol::{Bootstrap, Message};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub(super) const AREA: Area = Area { name: "alerts", on_update, tick, ..Area::NONE };

/// Lines of one conversation, as many as Android shows.
const LINES: usize = 7;
/// Further back than this is not told again after a pause; the marks for
/// unread messages say it.
const CATCH_UP: u64 = 300;
const FILE: &str = "phone-notifications.json";

struct Line {
    message: String,
    who: String,
    text: String,
    at: u64,
}

/// The notification of one conversation.
struct Shown {
    server_id: String,
    target: Target,
    newest: u64,
    title: Option<String>,
    guild: String,
    lines: Vec<Line>,
}

#[derive(Default)]
struct State {
    /// By the page's channel id, which is also the notification's name.
    shown: BTreeMap<String, Shown>,
    /// The page's ids of messages that were told, so nobody tells one twice.
    told: VecDeque<String>,
    /// Friends and friend requests of each server when last seen.
    people: HashMap<String, (HashSet<String>, HashSet<String>)>,
    logins: Option<(usize, usize)>,
    way: Option<way::Way>,
}

/// How far each server's changes were read, also by the run before.
#[derive(Default)]
struct Reached {
    file: PathBuf,
    before: HashMap<String, u64>,
    now: BTreeMap<String, u64>,
    unsaved: Option<Instant>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static REACHED: Mutex<Option<Reached>> = Mutex::new(None);
static OPENING: Mutex<Option<(String, Instant)>> = Mutex::new(None);
/// The person's switch in Relay's settings, which the page keeps.
static ON: AtomicBool = AtomicBool::new(true);

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|held| held.into_inner())
}

fn with<T>(work: impl FnOnce(&mut State) -> T) -> T {
    work(held(&STATE).get_or_insert_with(State::default))
}

/// Before anything connects.
pub(super) fn begin(core: &Core) {
    let file = core.data_dir().join(FILE);
    let saved: Value = std::fs::read(&file).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
    ON.store(saved["on"].as_bool() != Some(false), Ordering::Relaxed);
    let before = saved["reached"].as_object().cloned().unwrap_or_default();
    let before: HashMap<String, u64> = before.into_iter().filter_map(|(url, at)| Some((url, at.as_u64()?))).collect();
    // A server that does not answer today keeps its place.
    let now = before.iter().map(|(url, at)| (url.clone(), *at)).collect();
    *held(&REACHED) = Some(Reached { file, before, now, unsaved: None });
}

/// Where to go on reading a server's changes. Android may have ended Relay
/// since: what was sent meanwhile is told now, unless the person is looking.
pub(crate) fn start_from(url: &str, latest: u64) -> u64 {
    let mut reached = held(&REACHED);
    let Some(reached) = reached.as_mut() else { return latest };
    let before = reached.before.remove(url);
    let from = before.filter(|before| !focused() && *before < latest && latest - before <= CATCH_UP).unwrap_or(latest);
    reached.now.insert(url.to_owned(), from);
    reached.unsaved.get_or_insert_with(Instant::now);
    from
}

fn reached(url: &str, sequence: u64, first: bool) {
    let mut reached = held(&REACHED);
    let Some(reached) = reached.as_mut() else { return };
    let at = reached.now.entry(url.to_owned()).or_insert(0);
    if *at == sequence || first && *at != 0 && *at < sequence {
        return;
    }
    *at = sequence;
    reached.unsaved.get_or_insert_with(Instant::now);
}

fn save(at_once: bool) {
    let mut reached = held(&REACHED);
    let Some(reached) = reached.as_mut() else { return };
    if !reached.unsaved.is_some_and(|since| at_once || since.elapsed() > Duration::from_secs(1)) {
        return;
    }
    reached.unsaved = None;
    let text = json!({"on": ON.load(Ordering::Relaxed), "reached": reached.now}).to_string();
    let partial = reached.file.with_extension("partial");
    let saved = std::fs::write(&partial, text).and_then(|()| std::fs::rename(&partial, &reached.file));
    if let Err(error) = saved {
        log_line!("android", "the state of the notifications was not saved: {error}");
    }
}

/// The switch in Relay's settings.
pub(crate) fn switched(on: bool) {
    if ON.swap(on, Ordering::Relaxed) != on {
        if let Some(reached) = held(&REACHED).as_mut() {
            reached.unsaved.get_or_insert_with(Instant::now);
        }
        save(true);
    }
}

/// The person tapped a notification or swept it away.
pub(crate) fn gone(name: &str) {
    with(|state| state.shown.remove(name));
}

/// Opens an address of the page as soon as the page can.
pub(crate) fn open(address: &str) {
    *held(&OPENING) = Some((address.to_owned(), Instant::now()));
}

fn told(state: &mut State, message: &str) -> bool {
    if state.told.iter().any(|known| known == message) {
        return true;
    }
    if state.told.len() >= 200 {
        state.told.pop_front();
    }
    state.told.push_back(message.to_owned());
    false
}

/// The page wants to tell something. It may still run while Relay is away;
/// what the core has told then is not said twice.
pub(super) fn from_page(title: &str, body: &str, url: &str) -> bool {
    if !focused() && !ON.load(Ordering::Relaxed) {
        return true;
    }
    let mut parts = url.trim_start_matches("/channels/").split('/').skip(1);
    let (channel, message) = (parts.next(), parts.next());
    let known = match message {
        Some(message) => with(|state| told(state, message)),
        // Friend requests: `people_changed`.
        None => !focused() && url == "/channels/@me",
    };
    known || tell("notify", json!({
        "name": channel.unwrap_or("relay"), "title": title, "body": body, "url": url,
    }))
}

/// A message arrived. `value` is what the page gets.
pub(super) fn message(core: &mut Core, server_id: &str, target: &Target, message: &Message, value: &Value, guild: Option<&str>) {
    if focused() || !ON.load(Ordering::Relaxed) {
        return;
    }
    let (Some(server), Some(id), Some(channel)) = (core.server(server_id), value["id"].as_str(), value["channel_id"].as_str()) else {
        return;
    };
    let own = &server.user.id;
    let busy = core.servers().iter().any(|server| {
        server.presence.iter().any(|presence| presence.user_id == server.user.id && presence.status == "dnd")
    });
    if message.author.id == *own || busy || server.social.blocked.contains(&message.author.id) || is_read(server, target, message.sequence) {
        return;
    }
    let place = match target {
        Target::Channel(id) => server.channels.iter().find(|known| known.id == *id),
        Target::Direct(_) => None,
    };
    let thread = match target {
        Target::Channel(id) => server.conversations.iter().find(|known| known.channel_id == *id),
        Target::Direct(_) => None,
    };
    let parent = place.and_then(|place| place.category_id.clone()).or_else(|| thread.and_then(|thread| thread.parent_id.clone()));
    let title = match (guild, place) {
        (Some(_), Some(place)) => Some(format!("#{}, {}", place.name, server.server_name)),
        (Some(_), None) => Some(server.server_name.clone()),
        (None, Some(group)) => Some(Some(group.name.trim()).filter(|name| !name.is_empty()).unwrap_or("Group").to_owned()),
        (None, None) => None,
    };
    let mentioned = message.mentions.contains(own);
    let parent = parent.map(|parent| messaging::channel_snowflake(core, server_id, &parent));
    let settings = people::guild_settings(core, guild.unwrap_or("@me"));
    let place = Place { channel, parent: parent.as_deref(), private: guild.is_none() };
    if !alert_rules::wanted(&settings, &place, mentioned, core.now_ms()) || with(|state| told(state, id)) {
        return;
    }
    let line = Line {
        message: message.id.clone(),
        who: alert_rules::author(value),
        text: alert_rules::text(value).chars().filter(|c| !c.is_control() || *c == '\n').take(400).collect(),
        at: value["timestamp"].as_str().and_then(rules::parse_iso).unwrap_or_else(|| core.now_ms()),
    };
    with(|state| {
        let shown = state.shown.entry(channel.to_owned()).or_insert_with(|| Shown {
            server_id: server_id.to_owned(),
            target: target.clone(),
            newest: 0,
            title: None,
            guild: guild.unwrap_or("@me").to_owned(),
            lines: Vec::new(),
        });
        shown.title = title;
        shown.newest = shown.newest.max(message.sequence);
        shown.lines.push(line);
        if shown.lines.len() > LINES {
            shown.lines.remove(0);
        }
        show(channel, shown, id, false);
    });
}

fn show(channel: &str, shown: &Shown, message: &str, silent: bool) {
    let lines: Vec<Value> = shown.lines.iter().map(|line| json!({"who": line.who, "text": line.text, "at": line.at})).collect();
    let last = shown.lines.last().map(|line| line.who.as_str()).unwrap_or("Relay");
    tell("notify", json!({
        "name": channel,
        "title": shown.title.as_deref().unwrap_or(last),
        "group": shown.title.is_some(),
        "lines": lines,
        "silent": silent,
        "url": format!("/channels/{}/{channel}/{message}", shown.guild),
    }));
}

/// A message was deleted: nobody should read it on the lock screen.
pub(super) fn deleted(message: &str) {
    with(|state| {
        let Some((channel, shown)) = state.shown.iter_mut().find(|(_, shown)| shown.lines.iter().any(|line| line.message == message)) else {
            return;
        };
        shown.lines.retain(|line| line.message != message);
        let channel = channel.clone();
        if shown.lines.is_empty() {
            state.shown.remove(&channel);
            tell("notify.cancel", channel.into());
        } else {
            show(&channel, shown, "", true);
        }
    });
}

fn is_read(server: &Bootstrap, target: &Target, sequence: u64) -> bool {
    server.read_states.iter().any(|read| {
        let here = match target {
            Target::Channel(id) => read.channel_id.as_ref() == Some(id),
            Target::Direct(id) => read.peer_id.as_ref() == Some(id),
        };
        here && sequence > 0 && read.last_read_sequence >= sequence
    })
}

fn on_update(core: &mut Core, update: &Update) {
    match update {
        Update::Changes { origin, changes } => {
            if let Some(last) = changes.last() {
                reached(&origin.url, last.sequence, false);
            }
        }
        Update::Connected { url, bootstrap, .. } | Update::AccountLoginComplete { url, bootstrap, .. } => {
            snapshot(url, bootstrap);
        }
        Update::CommunityBootstrap { url, bootstrap } => snapshot(url, bootstrap),
        Update::Bootstrap(bootstrap) => {
            if let Some(url) = core.server_url(&bootstrap.server_id).map(str::to_owned) {
                snapshot(&url, bootstrap);
            }
        }
        _ => {}
    }
}

fn snapshot(url: &str, server: &Bootstrap) {
    reached(url, server.latest_change_sequence, true);
    // Read here or on another device: the notification has done its work.
    let read: Vec<String> = with(|state| {
        let done = |shown: &Shown| shown.server_id == server.server_id && is_read(server, &shown.target, shown.newest);
        let read: Vec<String> = state.shown.iter().filter(|(_, shown)| done(shown)).map(|(name, _)| name.clone()).collect();
        read.iter().for_each(|name| drop(state.shown.remove(name)));
        read
    });
    for name in read {
        tell("notify.cancel", name.into());
    }
    people_changed(server);
}

fn people_changed(server: &Bootstrap) {
    if !rules::has_social(server) {
        return;
    }
    let friends: HashSet<String> = server.social.friends.iter().cloned().collect();
    let incoming: HashSet<String> = server.social.incoming.iter().cloned().collect();
    let before = with(|state| state.people.insert(server.server_id.clone(), (friends.clone(), incoming.clone())));
    let Some((old_friends, old_incoming)) = before else { return };
    if focused() || !ON.load(Ordering::Relaxed) {
        return;
    }
    let name = |id: &String| {
        let user = server.members.iter().find(|user| user.id == *id)?;
        Some(Some(user.profile.display_name.trim()).filter(|name| !name.is_empty()).unwrap_or(&user.username).to_owned())
    };
    let news = incoming.difference(&old_incoming).map(|id| (id, "Friend request", "sent you a friend request"));
    // Whoever this account had asked, and who said yes.
    let news = news.chain(friends.difference(&old_friends).filter(|id| !old_incoming.contains(*id)).map(|id| (id, "Friend added", "is now your friend!")));
    for (id, title, text) in news {
        if let Some(name) = name(id) {
            tell("notify", json!({"name": format!("friend-{id}"), "title": title, "body": format!("{name} {text}"), "url": "/channels/@me"}));
        }
    }
}

fn tick(core: &mut Core) {
    save(false);
    let now = core.now_ms();
    if with(|state| state.way.get_or_insert_with(way::Way::new).news()) == way::News::Changed {
        core.keeper.soon(now);
    }
    // The page can be told once it has its connection.
    if core.greeting.is_none() && core.engine.connections().next().is_some() {
        if let Some((address, since)) = held(&OPENING).take() {
            if since.elapsed() < Duration::from_secs(60) {
                core.deliver(&json!({"kind": "event", "topic": "people", "value": {"notification_click": {"url": address}}}));
            }
        }
    }
    let logins = core.keeper.logins(now);
    if with(|state| state.logins.replace(logins)) != Some(logins) {
        let mut told = Map::new();
        told.insert("logins".into(), logins.0.into());
        told.insert("away".into(), logins.1.into());
        tell("logins", told.into());
    }
}
