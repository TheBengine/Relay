// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/gateway/transport/PooledGatewayConnection.ts

//! The live connection of the account that is signed in.

use super::event::Event;
use super::guild_sync::GuildSync;
use super::outgoing::*;
use super::socket::{op, News, Options, Socket, State};
use crate::listeners::{Listeners, Subscription};
use crate::log::Logger;
use crate::session::session;
use crate::timers::Timer;
use crate::turns::Waiting;
use base::Id;
use rx::Obs;
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use view::Str;

static LOG: Logger = Logger::new("GatewayConnection");

/// How long a lost connection stays unmentioned.
const INTERRUPTION_GRACE: f64 = 4000.0;
const READY_TIMEOUT: f64 = 60_000.0;
const VOICE_SIGNAL_MAX_BYTES: usize = 16_000;

/// What the connection needs to know of the window. All of it is asked when it is needed.
#[derive(Clone, Copy)]
pub struct Surroundings {
    /// The community that is open, or the one of the open channel.
    pub selected_guild: fn() -> Option<Id>,
    /// Asked for once at each start; later changes come through [`Connection::update_presence`].
    pub presence: fn() -> Option<Presence>,
    pub is_mobile: fn() -> bool,
    /// The window shows saved content until the first READY.
    pub shows_restored_view: fn() -> bool,
}

/// Where the server believes the person is.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Geo {
    pub country_code: Option<Str>,
    pub latitude: Option<Str>,
    pub longitude: Option<Str>,
}

pub struct Connection {
    pub connected: Obs<bool>,
    pub connecting: Obs<bool>,
    /// Between READY or RESUMED and the end of the connection. It stays true while a lost connection comes back.
    pub ready: Obs<bool>,
    /// Lost for more than four seconds.
    pub interrupted: Obs<bool>,
    pub session_id: Obs<Option<Str>>,
    /// Counts up each time the connection comes or goes.
    pub epoch: Obs<u32>,
    pub geo: Obs<Geo>,
    socket: RefCell<Option<Rc<Socket>>>,
    url: RefCell<Option<Str>>,
    around: Cell<Surroundings>,
    grace: RefCell<Option<Timer>>,
    ready_timeout: RefCell<Option<Timer>>,
    waiting: Waiting,
    guild_sync: GuildSync,
    live: Listeners<Live>,
    problems: Listeners<Problem>,
}

/// The connection works (again). READY's own content comes right after, as an event.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Live {
    Ready,
    Resumed,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Problem {
    /// The server says so; the connection lives on.
    Reported { code: Str, message: Str },
    /// The server speaks another language. The connection is over and the crash screen takes the window.
    Fatal(Str),
}

rx::store! {
    pub fn connection() -> Connection = Connection {
        connected: Obs::new(false),
        connecting: Obs::new(false),
        ready: Obs::new(false),
        interrupted: Obs::new(false),
        session_id: Obs::new(None),
        epoch: Obs::new(0),
        geo: Obs::new(Geo::default()),
        socket: RefCell::new(None),
        url: RefCell::new(None),
        around: Cell::new(Surroundings {
            selected_guild: || None,
            presence: || None,
            is_mobile: || false,
            shows_restored_view: || false,
        }),
        grace: RefCell::new(None),
        ready_timeout: RefCell::new(None),
        waiting: Waiting::new(),
        guild_sync: GuildSync::new(),
        live: Listeners::new(),
        problems: Listeners::new(),
    };
}

impl Connection {
    pub fn install(&self, around: Surroundings) {
        self.around.set(around);
    }

    /// The address that the server's description of itself names.
    pub(crate) fn configure(&self, url: Option<Str>) {
        self.url.replace(url);
    }

    pub fn on_live(&'static self, run: impl Fn(Live) + 'static) -> Subscription {
        self.live.add(move |live| run(*live))
    }

    pub fn on_problem(&'static self, run: impl Fn(&Problem) + 'static) -> Subscription {
        self.problems.add(run)
    }

    pub(super) fn selected_guild(&self) -> Option<Id> {
        (self.around.get().selected_guild)().filter(|guild| guild.is_snowflake())
    }

    fn socket(&self) -> Option<Rc<Socket>> {
        self.socket.borrow().clone()
    }

    fn live_socket(&self) -> Option<Rc<Socket>> {
        self.socket().filter(|socket| socket.is_connected())
    }

    /// Connects as the account that is signed in. False without one, or without a server.
    pub fn start(&'static self) -> bool {
        self.drop_socket();
        let (Some(token), Some(url)) = (session().token(), self.url.borrow().clone()) else {
            rx::batch(|| self.reset());
            return false;
        };
        rx::batch(|| {
            self.connecting.set(true);
            self.ready.set(false);
            self.restore();
        });
        let around = self.around.get();
        let options = Options {
            url,
            token,
            properties: crate::client_info::gateway_properties(&self.geo.get_untracked()),
            presence: (around.presence)(),
            initial_guild_id: self.selected_guild(),
            shows_restored_view: around.shows_restored_view,
        };
        let initial_guild = options.initial_guild_id;
        let own = Rc::new(RefCell::new(std::rc::Weak::<Socket>::new()));
        let socket = Socket::new(options, {
            let own = own.clone();
            move |news| {
                let socket = own.borrow().upgrade();
                let current = self.socket();
                if let (Some(socket), Some(current)) = (socket, current) {
                    if Rc::ptr_eq(&socket, &current) {
                        rx::batch(|| self.hear(&socket, news, initial_guild));
                    }
                }
            }
        });
        own.replace(Rc::downgrade(&socket));
        super::wakeups::watch();
        self.socket.replace(Some(socket.clone()));
        let timer = Timer::after(READY_TIMEOUT, move || {
            if self.ready.get_untracked() || !self.socket().is_some_and(|now| Rc::ptr_eq(&now, &socket)) {
                return;
            }
            match socket.state() {
                State::Connecting => socket.disconnect(4000, "Gateway session did not become ready", true),
                State::Reconnecting => LOG.warn("Not ready yet, leaving the socket to its reconnect backoff"),
                _ => self.stop(),
            }
        });
        self.ready_timeout.replace(Some(timer));
        if let Some(socket) = self.socket() {
            socket.connect();
        }
        true
    }

    /// Ends the connection, for signing out and for another account.
    pub fn stop(&self) {
        self.drop_socket();
        rx::batch(|| {
            self.restore();
            self.reset();
        });
        self.waiting.look_again();
    }

    /// True once READY has come, false when the connection ended before.
    pub async fn until_ready(&self) -> bool {
        self.waiting.until(|| self.ready.get_untracked() || self.socket.borrow().is_none()).await;
        self.ready.get_untracked()
    }

    fn drop_socket(&self) {
        self.ready_timeout.take();
        if let Some(socket) = self.socket.take() {
            socket.retire();
        }
        rx::batch(|| {
            self.connected.set(false);
            self.connecting.set(false);
        });
    }

    fn reset(&self) {
        self.connected.set(false);
        self.connecting.set(false);
        self.ready.set(false);
        self.session_id.set(None);
        self.geo.set(Geo::default());
        self.guild_sync.reset();
    }

    fn restore(&self) {
        self.grace.take();
        self.interrupted.set(false);
    }

    fn hear(&'static self, socket: &Rc<Socket>, news: News, initial_guild: Option<Id>) {
        match news {
            News::State { new, old } => self.state_changed(new, old),
            News::Ready { session_id } => {
                self.session_id.set(Some(session_id));
                self.now_live(initial_guild, Live::Ready);
            }
            News::Resumed => self.now_live(None, Live::Resumed),
            News::AuthenticationFailed => {
                LOG.error("Authentication failed: clearing client state and logging out");
                self.stop();
                session().token_refused();
            }
            News::Error { code, message } => self.problems.tell(&Problem::Reported { code, message }),
            News::Fatal(error) => {
                self.stop();
                self.problems.tell(&Problem::Fatal(error.into()));
            }
            News::Event { name, payload, receipt } => {
                if socket.is_current(receipt) {
                    let result = self.event(&name, payload.get());
                    socket.processed(receipt, result);
                }
            }
        }
    }

    fn state_changed(&'static self, new: State, old: State) {
        if new == State::Connected || old == State::Connected {
            self.epoch.update(|epoch| *epoch = epoch.wrapping_add(1));
        }
        self.connected.set(new == State::Connected);
        self.connecting.set(matches!(new, State::Connecting | State::Reconnecting));
        if new == State::Connected {
            return self.restore();
        }
        self.guild_sync.socket_lost();
        if new == State::Disconnected {
            self.ready.set(false);
            self.grace.take();
            self.interrupted.set(true);
        } else if old == State::Connected && self.grace.borrow().is_none() && !self.interrupted.get_untracked() {
            let timer = Timer::after(INTERRUPTION_GRACE, move || {
                self.grace.take();
                if !self.connected.get_untracked() {
                    self.interrupted.set(true);
                }
            });
            self.grace.replace(Some(timer));
        }
    }

    fn now_live(&'static self, initial_guild: Option<Id>, live: Live) {
        self.connected.set(true);
        self.connecting.set(false);
        self.ready.set(true);
        self.ready_timeout.take();
        // IDENTIFY named this community, so READY brings all of it.
        if let Some(guild) = initial_guild {
            self.guild_sync.completed(guild);
        }
        self.live.tell(&live);
        self.guild_sync.flush();
        self.waiting.look_again();
    }

    /// An event that cannot be read is left out, except READY, without which there is nothing to show.
    fn event(&self, name: &str, payload: &str) -> Result<(), String> {
        let event = match Event::read(name, payload) {
            Ok(event) => event,
            Err(error) if name == "READY" => return Err(error.to_string()),
            Err(error) => {
                LOG.error(format_args!("{name} could not be read: {error}"));
                return Ok(());
            }
        };
        match &event {
            Event::Ready(ready) => {
                if session().user_id().is_some_and(|user| user != ready.user.id) {
                    return Err("READY is for another user".into());
                }
                self.geo.set(Geo {
                    country_code: ready.country_code.value().cloned(),
                    latitude: ready.latitude.value().cloned(),
                    longitude: ready.longitude.value().cloned(),
                });
            }
            Event::GuildSync(guild) => self.guild_sync.completed(guild.id),
            Event::Unknown(..) => LOG.debug(format_args!("No handler for {name}")),
            _ => {}
        }
        super::dispatch(&event);
        Ok(())
    }

    pub(crate) fn set_token(&self, token: Str) {
        if let Some(socket) = self.socket() {
            socket.set_token(token);
        }
    }

    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    /// The page can be seen again, or the network is back (`at_once`).
    pub(crate) fn probe(&self, reason: &str, at_once: bool) {
        if let Some(socket) = self.socket() {
            socket.probe(reason, at_once);
        }
    }

    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) fn force_reconnect(&self, reason: &str) {
        if let Some(socket) = self.socket() {
            socket.force_reconnect(reason);
        }
    }

    /// False when nothing could be sent, as with all the others that answer.
    pub fn update_subscriptions(&self, subscriptions: &BTreeMap<Id, GuildSubscription>) -> bool {
        let Some(socket) = self.live_socket() else { return false };
        socket.send(op::LAZY_REQUEST, json!({"subscriptions": subscriptions}))
    }

    pub fn request_guild_members(&self, mut request: MemberRequest) -> bool {
        let Some(socket) = self.live_socket() else { return false };
        request.guild_ids = unique(request.guild_ids);
        if !request.guild_ids.is_empty() {
            request.guild_id = None;
        } else if request.guild_id.is_none() {
            return false;
        }
        request.user_ids = request.user_ids.map(unique);
        socket.send(op::REQUEST_GUILD_MEMBERS, json!(request))
    }

    pub fn request_guild_counts(&self, guilds: impl IntoIterator<Item = Id>) {
        let guilds = unique(guilds);
        if let Some(socket) = self.live_socket().filter(|_| !guilds.is_empty()) {
            socket.send(op::REQUEST_GUILD_COUNTS, json!({"guild_ids": guilds}));
        }
    }

    pub fn request_channel_member_counts(
        &self,
        guild: Id,
        channels: impl IntoIterator<Item = Id>,
        nonce: Option<Str>,
    ) {
        let channels = unique(channels);
        let Some(socket) = self.live_socket().filter(|_| !channels.is_empty()) else { return };
        let mut request = json!({"guild_id": guild, "channel_ids": channels});
        if let Some(nonce) = nonce {
            request["nonce"] = json!(nonce);
        }
        socket.send(op::REQUEST_CHANNEL_MEMBER_COUNTS, request);
    }

    pub fn is_connected(&self) -> bool {
        self.live_socket().is_some()
    }

    pub fn request_forum_unreads(&self, guild: Id, channel: Id, threads: &[ThreadRead]) {
        if let Some(socket) = self.live_socket() {
            let request = json!({"guild_id": guild, "channel_id": channel, "threads": threads});
            socket.send(op::REQUEST_FORUM_UNREADS, request);
        }
    }

    /// Remembered, and sent when there is a connection.
    pub fn update_presence(&self, update: PresenceUpdate) {
        let Some(socket) = self.socket() else { return };
        {
            let mut presence = socket.presence.borrow_mut();
            let current = presence.take().unwrap_or_default();
            *presence = Some(Presence {
                status: update.status.clone(),
                afk: update.afk.unwrap_or(current.afk),
                mobile: update.mobile.unwrap_or(current.mobile),
                custom_status: update.custom_status.clone().unwrap_or(current.custom_status),
            });
        }
        if socket.is_connected() {
            socket.send(op::PRESENCE_UPDATE, json!(update));
        }
    }

    pub fn update_voice_state(&self, state: &VoiceStateUpdate) -> bool {
        let Some(socket) = self.socket() else { return false };
        let mut update = json!(state);
        update["is_mobile"] = json!((self.around.get().is_mobile)());
        let geo = self.geo.get_untracked();
        for (name, value) in [("latitude", geo.latitude), ("longitude", geo.longitude)] {
            if let Some(value) = value {
                update[name] = json!(value);
            }
        }
        socket.send(op::VOICE_STATE_UPDATE, update)
    }

    pub fn send_voice_signal(&self, signal: &VoiceSignal) -> SignalSent {
        let Some(socket) = self.live_socket() else { return SignalSent::Unsent };
        let text = json!({"op": op::VOICE_SIGNAL, "d": signal}).to_string();
        if text.len() > VOICE_SIGNAL_MAX_BYTES {
            LOG.warn(format_args!("Refusing voice signal of {} bytes", text.len()));
            return SignalSent::Oversized;
        }
        if socket.send_text(&text) { SignalSent::Sent } else { SignalSent::Unsent }
    }

    /// Asks for the whole community unless this session already has it; `force` asks anyway.
    pub fn sync_guild(&'static self, guild: Id, force: bool) {
        self.guild_sync.sync(guild, force);
    }

    pub fn has_synced_guild(&self, guild: Id) -> bool {
        self.guild_sync.has_completed(guild)
    }
}
