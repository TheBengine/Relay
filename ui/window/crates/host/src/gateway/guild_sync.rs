// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/gateway/transport/GatewayGuildSubscriptionSynchronizer.ts

//! Asks for a whole community once per session, and again when no answer comes.

use super::connection::connection;
use super::outgoing::GuildSubscription;
use crate::log::Logger;
use crate::timers::{random, Timer};
use base::Id;
use std::cell::RefCell;
use std::collections::BTreeMap;
use view::Str;

static LOG: Logger = Logger::new("GatewayGuildSubscriptionSynchronizer");

const TIMEOUT: f64 = 10_000.0;
const MAX_TIMEOUT: f64 = 60_000.0;

struct Request {
    nonce: u64,
    attempts: i32,
    sent: bool,
    _timer: Option<Timer>,
}

pub(super) struct GuildSync {
    requests: RefCell<BTreeMap<Id, Request>>,
    /// The session in which each community came.
    done: RefCell<BTreeMap<Id, Str>>,
}

impl GuildSync {
    pub const fn new() -> Self {
        Self { requests: RefCell::new(BTreeMap::new()), done: RefCell::new(BTreeMap::new()) }
    }

    pub fn sync(&'static self, guild: Id, force: bool) {
        if !guild.is_snowflake() {
            return;
        }
        let current = self.requests.borrow().get(&guild).map(|request| (request.nonce, request.sent));
        if !force && (self.has_completed(guild) || current.is_some_and(|(_, sent)| sent)) {
            return;
        }
        let nonce = current.filter(|_| !force).map_or_else(new_nonce, |(nonce, _)| nonce);
        self.send(guild, nonce, 1);
    }

    fn send(&'static self, guild: Id, nonce: u64, attempts: i32) {
        self.forget(guild);
        let subscription = GuildSubscription {
            active: Some(true),
            sync: Some(true),
            sync_nonce: Some(nonce),
            ..GuildSubscription::default()
        };
        let connection = connection();
        let sent = connection.ready.get_untracked()
            && connection.update_subscriptions(&BTreeMap::from([(guild, subscription)]));
        let timeout = (TIMEOUT * 2f64.powi(attempts - 1)).min(MAX_TIMEOUT);
        let timer = Timer::after(timeout, move || self.retry(guild, nonce, attempts));
        self.requests.borrow_mut().insert(guild, Request { nonce, attempts, sent, _timer: Some(timer) });
    }

    fn retry(&'static self, guild: Id, nonce: u64, attempts: i32) {
        let sent = match self.requests.borrow().get(&guild) {
            Some(request) if request.nonce == nonce && request.attempts == attempts => request.sent,
            _ => return,
        };
        if connection().selected_guild() != Some(guild) {
            self.requests.borrow_mut().insert(guild, Request { nonce, attempts, sent: false, _timer: None });
            return;
        }
        if sent {
            LOG.warn(format_args!("GUILD_SYNC did not arrive in time, asking again ({guild}, {attempts})"));
        }
        self.send(guild, nonce, attempts.saturating_add(1));
    }

    pub fn has_completed(&self, guild: Id) -> bool {
        let session = connection().session_id.get_untracked();
        session.is_some() && self.done.borrow().get(&guild) == session.as_ref()
    }

    pub fn completed(&self, guild: Id) {
        if let Some(session) = connection().session_id.get_untracked() {
            self.done.borrow_mut().insert(guild, session);
            self.forget(guild);
        }
    }

    /// Sends what could not be sent before, and asks for the open community.
    pub fn flush(&'static self) {
        let unsent = |(guild, request): (&Id, &Request)| (!request.sent).then_some(*guild);
        let mut guilds: Vec<Id> = self.requests.borrow().iter().filter_map(unsent).collect();
        guilds.extend(connection().selected_guild().filter(|guild| !guilds.contains(guild)));
        guilds.into_iter().for_each(|guild| self.sync(guild, false));
    }

    fn forget(&self, guild: Id) {
        let gone = self.requests.borrow_mut().remove(&guild);
        drop(gone);
    }

    /// The socket is gone, so nothing that was sent will be answered.
    pub fn socket_lost(&self) {
        for request in self.requests.borrow_mut().values_mut() {
            request.sent = false;
            request._timer = None;
        }
    }

    pub fn reset(&self) {
        self.requests.take();
        self.done.take();
    }
}

fn new_nonce() -> u64 {
    (random() * 4_294_967_296.0) as u64 + 1
}
