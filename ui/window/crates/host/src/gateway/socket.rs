// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/gateway/transport/GatewaySocket.ts

//! One connection to the server: hello, heartbeats, resuming, and coming back after it was lost.

use super::outgoing::Presence;
use super::queue::Queue;
use super::transport::{self, Heard, Transport};
use crate::log::Logger;
use crate::timers::{now, random, Timer};
use base::Id;
use serde::Deserialize;
use serde_json::value::RawValue;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use view::Str;

static LOG: Logger = Logger::new("Gateway");

const HEARTBEAT_ACK: f64 = 15_000.0;
const RESUME_RESPONSE: f64 = 15_000.0;
const RESUME_WINDOW: f64 = 180_000.0;
const MIN_RECONNECT: f64 = 1000.0;
const MAX_RECONNECT: f64 = 10_000.0;
const MAX_RECONNECT_WHILE_EVENTS_FAIL: f64 = 60_000.0;
const MAX_RECONNECT_WHILE_RESTORED: f64 = 3000.0;
const RECONNECT_FLOOR: f64 = 500.0;
const RECONNECT_SPREAD: f64 = 2000.0;
const IDENTIFY_SPREAD: f64 = 1000.0;
const HELLO: f64 = 20_000.0;
const MAX_RETRY_HINT: f64 = 300_000.0;
const MAX_RETRY_HINT_JITTER: f64 = 5000.0;

const API_VERSION: u32 = 1;
/// Reactions in bundles, threads, visits to communities, stages.
const IDENTIFY_FLAGS: u32 = 2 | 4 | 8 | 16;

pub(super) mod op {
    pub const DISPATCH: u64 = 0;
    pub const HEARTBEAT: u64 = 1;
    pub const IDENTIFY: u64 = 2;
    pub const PRESENCE_UPDATE: u64 = 3;
    pub const VOICE_STATE_UPDATE: u64 = 4;
    pub const RESUME: u64 = 6;
    pub const RECONNECT: u64 = 7;
    pub const REQUEST_GUILD_MEMBERS: u64 = 8;
    pub const INVALID_SESSION: u64 = 9;
    pub const HELLO: u64 = 10;
    pub const HEARTBEAT_ACK: u64 = 11;
    pub const GATEWAY_ERROR: u64 = 12;
    pub const VOICE_SIGNAL: u64 = 13;
    pub const LAZY_REQUEST: u64 = 14;
    pub const REQUEST_GUILD_COUNTS: u64 = 15;
    pub const REQUEST_CHANNEL_MEMBER_COUNTS: u64 = 16;
    pub const REQUEST_FORUM_UNREADS: u64 = 28;
}

mod close {
    pub const UNKNOWN: u16 = 4000;
    pub const DECODE_ERROR: u16 = 4002;
    pub const AUTHENTICATION_FAILED: u16 = 4004;
    pub const INVALID_SEQ: u16 = 4007;
    pub const SESSION_TIMEOUT: u16 = 4009;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum State {
    Disconnected,
    Connecting,
    Connected,
    Reconnecting,
}

/// An answer to [`Socket::processed`]: which session this event belongs to.
#[derive(Clone, Copy)]
pub(super) struct Receipt {
    sequence: u64,
    generation: u64,
}

pub(super) enum News {
    State { new: State, old: State },
    Ready { session_id: Str },
    Resumed,
    AuthenticationFailed,
    Error { code: Str, message: Str },
    Event { name: String, payload: Box<RawValue>, receipt: Receipt },
    /// The server sent something that is not its protocol.
    Fatal(String),
}

pub(super) struct Options {
    pub url: Str,
    pub token: Str,
    pub properties: Value,
    pub presence: Option<Presence>,
    pub initial_guild_id: Option<Id>,
    pub shows_restored_view: fn() -> bool,
}

#[derive(Deserialize)]
struct Frame {
    op: u64,
    #[serde(default)]
    s: Option<u64>,
    #[serde(default)]
    t: Option<String>,
    #[serde(default)]
    d: Option<Box<RawValue>>,
}

impl Frame {
    fn read<T: serde::de::DeserializeOwned>(&self) -> Option<T> {
        serde_json::from_str(self.d.as_ref()?.get()).ok()
    }
}

type Slot = RefCell<Option<Timer>>;

pub(super) struct Socket {
    own: Weak<Self>,
    queue: Rc<Queue<News>>,
    url: Str,
    token: RefCell<Str>,
    properties: Value,
    pub presence: RefCell<Option<Presence>>,
    initial_guild_id: Option<Id>,
    shows_restored_view: fn() -> bool,

    transport: RefCell<Option<Rc<dyn Transport>>>,
    /// Which transport is heard; older ones are not.
    transport_number: Cell<u64>,
    state: Cell<State>,
    session_id: RefCell<Option<Str>>,
    sequence: Cell<u64>,
    generation: Cell<u64>,
    failures: Cell<u32>,

    reconnects: Cell<i32>,
    last_reconnect_at: Cell<f64>,
    retry_not_before: Cell<f64>,
    connect_started_at: Cell<f64>,
    ended_by_us: Cell<bool>,
    reconnect_at_once: Cell<bool>,

    interval: Cell<Option<f64>>,
    awaiting_ack: Cell<bool>,
    ack_at: Cell<Option<f64>>,
    heartbeat_at: Cell<Option<f64>>,
    message_at: Cell<Option<f64>>,

    heartbeat: Slot,
    ack: Slot,
    hello: Slot,
    resume: Slot,
    reconnect: Slot,
    invalid_session: Slot,
}

impl Socket {
    pub fn new(options: Options, tell: impl Fn(News) + 'static) -> Rc<Self> {
        let empty = || RefCell::new(None);
        Rc::new_cyclic(|own| Self {
            own: own.clone(),
            queue: Queue::new(tell),
            url: options.url,
            token: RefCell::new(options.token),
            properties: options.properties,
            presence: RefCell::new(options.presence),
            initial_guild_id: options.initial_guild_id,
            shows_restored_view: options.shows_restored_view,
            transport: RefCell::new(None),
            transport_number: Cell::new(0),
            state: Cell::new(State::Disconnected),
            session_id: RefCell::new(None),
            sequence: Cell::new(0),
            generation: Cell::new(0),
            failures: Cell::new(0),
            reconnects: Cell::new(0),
            last_reconnect_at: Cell::new(0.0),
            retry_not_before: Cell::new(0.0),
            connect_started_at: Cell::new(0.0),
            ended_by_us: Cell::new(false),
            reconnect_at_once: Cell::new(false),
            interval: Cell::new(None),
            awaiting_ack: Cell::new(false),
            ack_at: Cell::new(None),
            heartbeat_at: Cell::new(None),
            message_at: Cell::new(None),
            heartbeat: empty(),
            ack: empty(),
            hello: empty(),
            resume: empty(),
            reconnect: empty(),
            invalid_session: empty(),
        })
    }

    /// Runs `then` after `ms` unless the slot is emptied or filled again before.
    fn later(&self, slot: fn(&Self) -> &Slot, ms: f64, then: impl FnOnce(&Self) + 'static) {
        let own = self.own.clone();
        let timer = Timer::after(ms, move || {
            let Some(this) = own.upgrade() else { return };
            slot(&this).take();
            then(&this);
        });
        slot(self).replace(Some(timer));
    }

    fn tell(&self, news: News) {
        self.queue.push(news, None, 0);
    }

    pub fn state(&self) -> State {
        self.state.get()
    }
    pub fn is_connected(&self) -> bool {
        self.state.get() == State::Connected && self.is_open()
    }
    fn is_open(&self) -> bool {
        self.transport.borrow().as_ref().is_some_and(|transport| transport.is_open())
    }
    pub fn set_token(&self, token: Str) {
        self.token.replace(token);
    }

    pub fn connect(&self) {
        if matches!(self.state.get(), State::Connecting | State::Connected) {
            return;
        }
        if self.retry_hint_left() > 0.0 {
            self.set_state(State::Reconnecting);
            self.schedule_reconnect(false);
            return;
        }
        self.ended_by_us.set(false);
        self.connect_started_at.set(now());
        self.set_state(State::Connecting);
        self.open();
    }

    pub fn disconnect(&self, code: u16, reason: &str, resumable: bool) {
        LOG.info(format_args!("Disconnect requested: [{code}] {reason}, resumable={resumable}"));
        self.ended_by_us.set(!resumable);
        self.clear_waits();
        self.stop_heartbeat();
        let transport = self.transport.borrow().clone();
        if let Some(transport) = transport.filter(|transport| transport.is_open()) {
            transport.close(code, reason);
        }
        if resumable {
            self.set_state(State::Reconnecting);
            self.schedule_reconnect(true);
        } else {
            self.set_state(State::Disconnected);
        }
    }

    /// Ends it for good; nothing more is told.
    pub fn retire(&self) {
        self.clear_waits();
        self.stop_heartbeat();
        self.ended_by_us.set(true);
        let transport = self.transport.borrow().clone();
        if let Some(transport) = transport.filter(|transport| transport.is_open()) {
            transport.close(1000, "Client disconnecting");
        }
        self.drop_transport();
        self.state.set(State::Disconnected);
        self.queue.clear();
    }

    fn clear_waits(&self) {
        for slot in [&self.hello, &self.resume, &self.reconnect, &self.invalid_session] {
            slot.take();
        }
    }

    /// The page woke up, or the network came back (`at_once`).
    pub fn probe(&self, reason: &str, at_once: bool) {
        match self.state.get() {
            State::Connected => self.verify_freshness(reason),
            State::Disconnected if self.ended_by_us.get() => {}
            State::Reconnecting | State::Disconnected if at_once => {
                self.reconnect.take();
                self.reconnect_at_once.set(true);
                self.reconnects.set(0);
                self.connect();
            }
            State::Reconnecting | State::Disconnected => {
                if self.reconnect.borrow().is_none() {
                    self.set_state(State::Reconnecting);
                    self.schedule_reconnect(false);
                }
            }
            State::Connecting => {
                if self.connect_started_at.get() > 0.0 && now() - self.connect_started_at.get() > HELLO {
                    self.force_reconnect(&format!("Stuck connecting on resume: {reason}"));
                }
            }
        }
    }

    fn verify_freshness(&self, reason: &str) {
        let (Some(interval), Some(seen)) = (self.interval.get(), self.last_activity()) else { return };
        if now() - seen > (interval * 1.5).floor().max(30_000.0) {
            self.force_reconnect(&format!("Stale connection on resume: {reason}"));
        } else if !self.is_open() {
            self.force_reconnect(&format!("Inconsistent socket state on resume: {reason}"));
        } else {
            self.heartbeat.take();
            self.heartbeat_tick();
        }
    }

    pub fn force_reconnect(&self, reason: &str) {
        LOG.warn(format_args!("Forcing zombie socket teardown: {reason}"));
        self.clear_waits();
        self.stop_heartbeat();
        self.drop_transport();
        self.ended_by_us.set(false);
        self.reconnect_at_once.set(true);
        self.reconnects.set(0);
        self.set_state(State::Reconnecting);
        self.schedule_reconnect(true);
    }

    fn open(&self) {
        self.drop_transport();
        let number = self.transport_number.get();
        let own = self.own.clone();
        let hear = move |heard| {
            if let Some(this) = own.upgrade().filter(|this| this.transport_number.get() == number) {
                this.hear(heard);
            }
        };
        let separator = if self.url.contains('?') { '&' } else { '?' };
        let url = format!("{}{separator}v={API_VERSION}&encoding=json&compress=none", self.url);
        match transport::open(&url, Rc::new(hear)) {
            Ok(transport) => {
                self.transport.replace(Some(transport));
                self.later(|this| &this.hello, HELLO, |this| {
                    LOG.warn("HELLO not received in time");
                    this.disconnect(close::UNKNOWN, "Hello timeout", true);
                });
            }
            Err(error) => {
                LOG.error(format_args!("Failed to open the gateway transport: {error}"));
                self.connection_failed();
            }
        }
    }

    fn drop_transport(&self) {
        self.transport_number.set(self.transport_number.get() + 1);
        let gone = self.transport.take();
        drop(gone);
    }

    fn hear(&self, heard: Heard) {
        match heard {
            Heard::Open => LOG.info("Gateway connection established"),
            Heard::Text(text) => match serde_json::from_str::<Frame>(&text) {
                Ok(frame) => self.frame(frame, text.len()),
                Err(error) => self.fatal(error.to_string()),
            },
            Heard::Binary => self.fatal("Received binary data but no decompressor is configured".into()),
            Heard::Close { code, reason } => self.closed(code, &reason),
            Heard::Error => {
                LOG.error("Gateway transport error");
                self.connection_failed();
            }
        }
    }

    fn fatal(&self, error: String) {
        LOG.error(format_args!("Fatal gateway decode/parsing error: {error}"));
        self.disconnect(close::DECODE_ERROR, "Fatal message decode error", false);
        self.tell(News::Fatal(error));
    }

    fn closed(&self, code: u16, reason: &str) {
        LOG.warn(format_args!("Gateway connection closed [{code}] {reason}"));
        self.hello.take();
        self.stop_heartbeat();
        self.invalid_session.take();
        let resume_was_pending = self.resume.take().is_some();
        if code == close::AUTHENTICATION_FAILED {
            self.tell(News::AuthenticationFailed);
            self.set_state(State::Disconnected);
            return;
        }
        if resume_was_pending || matches!(code, close::INVALID_SEQ | close::SESSION_TIMEOUT) {
            self.clear_session();
        }
        self.connection_failed();
    }

    fn frame(&self, frame: Frame, bytes: usize) {
        self.message_at.set(Some(now()));
        match frame.op {
            op::DISPATCH => self.event(frame, bytes),
            op::HEARTBEAT => self.send_heartbeat(true),
            op::HEARTBEAT_ACK => {
                self.awaiting_ack.set(false);
                self.ack_at.set(Some(now()));
                self.ack.take();
            }
            op::HELLO => self.greeted(&frame),
            op::INVALID_SESSION => self.session_invalid(frame.read().unwrap_or(false)),
            op::RECONNECT => {
                self.reconnect_at_once.set(true);
                self.disconnect(close::UNKNOWN, "Server requested reconnect", true);
            }
            op::GATEWAY_ERROR => {
                #[derive(Deserialize)]
                struct Problem {
                    code: Str,
                    message: Str,
                }
                match frame.read::<Problem>() {
                    Some(Problem { code, message }) => self.tell(News::Error { code, message }),
                    None => LOG.warn("Gateway error payload had invalid shape"),
                }
            }
            _ => {}
        }
    }

    fn event(&self, frame: Frame, bytes: usize) {
        if let Some(sequence) = frame.s {
            self.sequence.set(self.sequence.get().max(sequence));
        }
        let Some(name) = frame.t.clone().filter(|name| !name.is_empty()) else { return };
        match name.as_str() {
            "READY" => {
                #[derive(Deserialize)]
                struct Start {
                    session_id: Str,
                }
                let Some(Start { session_id }) = frame.read() else {
                    return self.fatal("READY without a session_id".into());
                };
                self.session_id.replace(Some(session_id.clone()));
                self.retry_not_before.set(0.0);
                self.now_live();
                LOG.info(format_args!("Gateway READY, ready_ms={}", now() - self.connect_started_at.get()));
                self.tell(News::Ready { session_id });
            }
            "RESUMED" => {
                self.retry_not_before.set(0.0);
                self.resume.take();
                self.now_live();
                LOG.info("Gateway session resumed");
                let presence = self.presence.borrow().clone();
                if let Some(presence) = presence {
                    self.send(op::PRESENCE_UPDATE, json!(presence));
                }
                return self.tell(News::Resumed);
            }
            "RATE_LIMITED" => {
                #[derive(Deserialize)]
                struct Limit {
                    opcode: u64,
                    retry_after: f64,
                }
                if let Some(limit) = frame.read::<Limit>().filter(|l| l.opcode == op::IDENTIFY && l.retry_after > 0.0) {
                    return self.honour_retry_hint((limit.retry_after * 1000.0).ceil().min(MAX_RETRY_HINT));
                }
            }
            _ => {}
        }
        let payload = frame.d.unwrap_or_else(|| RawValue::NULL.to_owned());
        let receipt =
            Receipt { sequence: frame.s.unwrap_or(self.sequence.get()), generation: self.generation.get() };
        self.queue.push(News::Event { name: name.clone(), payload, receipt }, Some(&name), bytes);
    }

    fn now_live(&self) {
        self.ack_at.set(None);
        self.heartbeat_at.set(None);
        if self.failures.get() == 0 {
            self.reconnects.set(0);
        }
        self.set_state(State::Connected);
    }

    /// False for events of a session that has ended meanwhile.
    pub fn is_current(&self, receipt: Receipt) -> bool {
        receipt.generation == self.generation.get()
    }

    /// The stores have taken an event, or could not.
    pub fn processed(&self, receipt: Receipt, result: Result<(), String>) {
        if !self.is_current(receipt) {
            return;
        }
        let Err(error) = result else { return self.failures.set(0) };
        self.failures.set(self.failures.get() + 1);
        LOG.error(format_args!("Gateway dispatch processing failed at sequence {}: {error}", receipt.sequence));
        self.clear_session();
        self.disconnect(close::UNKNOWN, "Gateway dispatch processing failed", true);
    }

    fn greeted(&self, frame: &Frame) {
        #[derive(Deserialize)]
        struct Greeting {
            heartbeat_interval: f64,
        }
        self.hello.take();
        self.invalid_session.take();
        self.stop_heartbeat();
        self.interval.set(frame.read::<Greeting>().map(|greeting| greeting.heartbeat_interval));
        self.schedule_heartbeat(None);
        let session = self.session_id.borrow().clone().filter(|_| self.can_resume());
        match session {
            Some(session_id) => {
                LOG.info("Sending RESUME");
                let token = self.token.borrow().clone();
                self.send(op::RESUME, json!({"token": token, "session_id": session_id, "seq": self.sequence.get()}));
                self.later(|this| &this.resume, RESUME_RESPONSE, |this| {
                    LOG.warn("RESUMED not received in time, closing connection");
                    this.clear_session();
                    this.disconnect(close::UNKNOWN, "Resume response timeout", false);
                    this.ended_by_us.set(false);
                    this.connection_failed();
                });
            }
            None => self.identify(),
        }
    }

    fn identify(&self) {
        LOG.info("Sending IDENTIFY to gateway");
        let token = self.token.borrow().clone();
        let mut identity = json!({"token": token, "properties": self.properties, "flags": IDENTIFY_FLAGS});
        if let Some(presence) = &*self.presence.borrow() {
            identity["presence"] = json!(presence);
        }
        if let Some(guild) = self.initial_guild_id {
            identity["initial_guild_id"] = json!(guild);
        }
        self.send(op::IDENTIFY, identity);
    }

    fn session_invalid(&self, resumable: bool) {
        LOG.warn(format_args!("Session invalidated (resumable={resumable})"));
        self.invalid_session.take();
        if !resumable && self.resume.take().is_some() {
            self.clear_session();
            let delay = (random() * IDENTIFY_SPREAD).floor();
            return self.later(|this| &this.invalid_session, delay, Self::identify);
        }
        self.later(|this| &this.invalid_session, 2500.0 + random() * 1000.0, move |this| {
            if !resumable {
                this.clear_session();
            }
            this.reconnect_at_once.set(true);
            this.disconnect(close::UNKNOWN, "Invalid session", true);
        });
    }

    fn schedule_heartbeat(&self, delay: Option<f64>) {
        let Some(interval) = self.interval.get() else { return };
        let delay = delay.unwrap_or_else(|| {
            let jitter = (interval * 0.05).floor().min(1500.0);
            (interval * 0.8).floor().max(1000.0) + (random() * (jitter + 1.0)).floor()
        });
        self.later(|this| &this.heartbeat, delay, Self::heartbeat_tick);
    }

    /// A heartbeat that is put off has already chosen when; the source then lets the usual time win.
    fn heartbeat_tick(&self) {
        self.send_heartbeat(false);
        self.schedule_heartbeat(None);
    }

    fn send_heartbeat(&self, asked_for: bool) {
        if self.awaiting_ack.get() && !asked_for {
            let waited = self.heartbeat_at.get().map_or(0.0, |at| now() - at);
            if waited < HEARTBEAT_ACK {
                let skip = self.interval.get().map_or(HEARTBEAT_ACK, |interval| (interval * 0.75).floor());
                let skip = skip.min(HEARTBEAT_ACK).max(500.0);
                let until = if waited < skip { skip } else { HEARTBEAT_ACK };
                return self.schedule_heartbeat(Some((until - waited).max(500.0)));
            }
            return self.heartbeat_failed();
        }
        if !self.send(op::HEARTBEAT, json!(self.sequence.get())) {
            return self.heartbeat_failed();
        }
        self.awaiting_ack.set(true);
        self.heartbeat_at.set(Some(now()));
        self.later(|this| &this.ack, HEARTBEAT_ACK, |this| {
            if this.awaiting_ack.get() {
                this.heartbeat_failed();
            }
        });
        if asked_for {
            self.schedule_heartbeat(None);
        }
    }

    fn heartbeat_failed(&self) {
        LOG.warn("Heartbeat failed, reconnecting");
        self.reconnect_at_once.set(true);
        self.disconnect(close::UNKNOWN, "Heartbeat ACK timeout", true);
    }

    fn stop_heartbeat(&self) {
        self.heartbeat.take();
        self.ack.take();
        self.awaiting_ack.set(false);
        self.interval.set(None);
    }

    fn connection_failed(&self) {
        if self.ended_by_us.get() {
            return self.set_state(State::Disconnected);
        }
        self.set_state(State::Reconnecting);
        self.schedule_reconnect(true);
    }

    fn schedule_reconnect(&self, allow_immediate: bool) {
        if self.reconnect.borrow().is_some() {
            return;
        }
        let at_once = self.reconnect_at_once.take() && allow_immediate;
        let backoff = if at_once { reconnect_spread() } else { self.next_reconnect_delay() };
        let delay = backoff.max(self.retry_hint_left());
        LOG.info(format_args!("Scheduling reconnect in {delay}ms"));
        self.later(|this| &this.reconnect, delay, |this| {
            this.retry_not_before.set(0.0);
            if !this.can_resume() {
                this.clear_session();
            }
            this.connect();
        });
    }

    fn honour_retry_hint(&self, hint: f64) {
        let jitter = (random() * (hint * 0.2).min(MAX_RETRY_HINT_JITTER)).floor();
        self.retry_not_before.set(self.retry_not_before.get().max(now() + hint + jitter));
        LOG.warn(format_args!("Gateway asked to retry after {hint}ms"));
        if self.reconnect.take().is_some() {
            self.schedule_reconnect(false);
        }
    }

    fn retry_hint_left(&self) -> f64 {
        (self.retry_not_before.get() - now()).max(0.0)
    }

    fn next_reconnect_delay(&self) -> f64 {
        if now() - self.last_reconnect_at.get() < MIN_RECONNECT {
            return MIN_RECONNECT + reconnect_spread();
        }
        self.last_reconnect_at.set(now());
        let cap = if self.failures.get() > 0 {
            MAX_RECONNECT_WHILE_EVENTS_FAIL
        } else if (self.shows_restored_view)() {
            MAX_RECONNECT_WHILE_RESTORED
        } else {
            MAX_RECONNECT
        };
        let ceiling = (MIN_RECONNECT * 2f64.powi(self.reconnects.get())).min(cap);
        self.reconnects.set(self.reconnects.get().saturating_add(1));
        (RECONNECT_FLOOR + random() * (ceiling - RECONNECT_FLOOR)).floor()
    }

    fn can_resume(&self) -> bool {
        self.session_id.borrow().is_some() && self.last_activity().is_none_or(|at| now() - at <= RESUME_WINDOW)
    }

    fn last_activity(&self) -> Option<f64> {
        [self.message_at.get(), self.ack_at.get(), self.heartbeat_at.get()].into_iter().flatten().reduce(f64::max)
    }

    fn clear_session(&self) {
        self.session_id.replace(None);
        self.sequence.set(0);
        self.message_at.set(None);
        self.generation.set(self.generation.get() + 1);
        self.ack_at.set(None);
        self.heartbeat_at.set(None);
    }

    pub fn send(&self, op: u64, payload: Value) -> bool {
        self.send_text(&json!({"op": op, "d": payload}).to_string())
    }

    pub fn send_text(&self, text: &str) -> bool {
        let transport = self.transport.borrow().clone();
        match transport.filter(|transport| transport.is_open()) {
            Some(transport) => transport.send(text),
            None => {
                LOG.warn("Attempted to send gateway payload while socket is not open");
                false
            }
        }
    }

    fn set_state(&self, new: State) {
        let old = self.state.replace(new);
        if old != new {
            self.tell(News::State { new, old });
        }
    }
}

fn reconnect_spread() -> f64 {
    (random() * RECONNECT_SPREAD).floor()
}
