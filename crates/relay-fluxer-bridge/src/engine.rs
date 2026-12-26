//! The bridge's state between the page and Relay's core: which Relay servers
//! are signed in, which gateway connections the page has open, and which HTTP
//! requests still wait for an answer.
//!
//! The engine does no I/O and has no clock. The host (the `relay-web` window
//! or the developer server) feeds it what arrives and the time, and carries
//! out the [`Effect`]s it queues.

use crate::gateway::{Out, Session, OP_LAZY_REQUEST, OP_REQUEST_GUILD_COUNTS};
use crate::ids::{IdMap, Kind};
use crate::inflate::Inflate;
use crate::world::{self, Scope};
use crate::{lazy, Dispatch, Ids, Response};
use relay_protocol::Bootstrap;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

/// A deferred answer that is not completed in this time gets a 504.
pub const TICKET_TIMEOUT_MS: u64 = 30_000;

/// One gateway connection of the page. The host chooses the numbers.
pub type Conn = u64;

/// A deferred HTTP answer. Get one from [`Engine::defer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ticket(pub u64);

/// What the host must do. Drain with [`Engine::take_effects`].
#[derive(Debug, PartialEq)]
pub enum Effect {
    /// Send a text frame on a gateway connection.
    Frame { conn: Conn, text: String },
    /// Close a gateway connection.
    Close {
        conn: Conn,
        code: u16,
        reason: String,
    },
    /// Answer the HTTP request that was deferred with this ticket.
    Answer { ticket: Ticket, response: Response },
}

/// What a client frame asks for that the engine cannot settle alone.
#[derive(Debug, PartialEq)]
pub enum Asked {
    /// Check the token, then call [`Engine::ready`] or [`Engine::reject`].
    Identify { conn: Conn, token: String },
    /// A guild's full state was asked for (op 14 `sync`). Run the area hooks
    /// on `guild`, then send it with [`Engine::dispatch_to`] as `GUILD_SYNC`.
    GuildSync {
        conn: Conn,
        server_id: String,
        guild: Value,
    },
    /// The page selected a joined server Relay has not connected to in this
    /// run. Connect to it; its `GUILD_CREATE` then fills the placeholder.
    Load { server_id: String },
    /// Any other opcode after READY. Offer it to the areas.
    Op { conn: Conn, op: u8, data: Value },
}

/// A joined server from Relay's saved list.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub server_id: String,
    pub name: String,
}

struct Connection {
    session: Session,
    inflate: Inflate,
    members: Option<MemberView>,
}

// The page displays one channel at a time. Remember only validated windows
// that were actually delivered to this connection, never an entire snapshot.
struct MemberView {
    guild: String,
    channel: String,
    pages: Vec<Dispatch>,
}

impl Connection {
    fn remember_view(&mut self, data: &Value, replies: &[Dispatch]) {
        if let Some(view) = &self.members {
            let request = &data["subscriptions"][&view.guild];
            let ranges = &request["member_list_channels"];
            if request["active"] == false
                || ranges
                    .get(&view.channel)
                    .is_some_and(|v| v.as_array().is_none_or(Vec::is_empty))
                || ranges.as_object().is_some_and(|m| m.is_empty())
            {
                self.members = None;
            }
        }
        let Some(last) = replies
            .iter()
            .rev()
            .find(|r| r.event == "GUILD_MEMBER_LIST_UPDATE")
        else {
            return;
        };
        let guild = last.data["guild_id"].as_str().unwrap_or_default();
        let channel = last.data["channel_id"].as_str().unwrap_or_default();
        if data["subscriptions"][guild]["active"] == false {
            return;
        }
        let pages = replies
            .iter()
            .filter(|r| {
                r.event == "GUILD_MEMBER_LIST_UPDATE"
                    && r.data["guild_id"] == guild
                    && r.data["channel_id"] == channel
            })
            .cloned()
            .collect();
        self.members = Some(MemberView {
            guild: guild.into(),
            channel: channel.into(),
            pages,
        });
    }
}

pub struct Engine {
    ids: IdMap,
    /// Signed-in Relay servers in the order they connected.
    servers: Vec<Bootstrap>,
    /// Every joined server, connected in this run or not.
    saved: Vec<Saved>,
    /// The person at a server Relay has a login for, for a READY before any
    /// server answered.
    own: Option<(String, relay_protocol::User)>,
    /// The server whose name and picture stand for the person.
    preferred: Option<String>,
    connections: BTreeMap<Conn, Connection>,
    /// Open tickets and when they expire.
    tickets: HashMap<u64, u64>,
    next_ticket: u64,
    effects: Vec<Effect>,
    /// How many events went to the page.
    sent: u64,
    /// The last snapshot of each guild the page got.
    snapshots: HashMap<String, Snapshot>,
}

/// Relay's core looks at the server every few seconds, mostly to find that
/// nothing happened. The page then need not go through the whole community
/// again.
struct Snapshot {
    print: u64,
    /// `Engine::sent` right after it. A later event may have changed what the
    /// page knows, so the next snapshot goes out even if it is the same.
    sent: u64,
    at_ms: u64,
}

/// An unchanged snapshot still goes out this often.
const SNAPSHOT_AGAIN_MS: u64 = 60_000;

fn print_of(value: &Value) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::hash::DefaultHasher::new();
    value.to_string().hash(&mut hasher);
    hasher.finish()
}

impl Engine {
    pub fn new(ids: IdMap) -> Self {
        Self {
            ids,
            servers: Vec::new(),
            saved: Vec::new(),
            own: None,
            preferred: None,
            connections: BTreeMap::new(),
            tickets: HashMap::new(),
            next_ticket: 1,
            effects: Vec::new(),
            sent: 0,
            snapshots: HashMap::new(),
        }
    }

    /// Build READY without duplicating every server's members and channels.
    pub fn servers_and_ids(&mut self) -> (&[Bootstrap], &mut IdMap) {
        (&self.servers, &mut self.ids)
    }

    pub fn ids(&mut self) -> &mut IdMap {
        &mut self.ids
    }

    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    // Servers

    /// A server connected or sent a fresh snapshot. Returns true when the
    /// server is new to the engine.
    pub fn set_server(&mut self, bootstrap: Bootstrap) -> bool {
        match self
            .servers
            .iter_mut()
            .find(|known| known.server_id == bootstrap.server_id)
        {
            Some(known) => {
                *known = bootstrap;
                false
            }
            None => {
                self.servers.push(bootstrap);
                true
            }
        }
    }

    /// The joined servers from Relay's saved list. Those without a snapshot
    /// are shown as placeholders in READY.
    pub fn set_saved(&mut self, saved: Vec<Saved>) {
        self.saved = saved;
    }

    /// Who the person is while no server has answered, and the server they are
    /// shown as when several have.
    pub fn set_own(
        &mut self,
        own: Option<(String, relay_protocol::User)>,
        preferred: Option<String>,
    ) {
        self.own = own;
        self.preferred = preferred;
    }

    fn identity(&self) -> Option<(&str, &relay_protocol::User)> {
        self.preferred
            .as_deref()
            .and_then(|id| self.server(id))
            .or(self.servers.first())
            .map(|server| (server.server_id.as_str(), &server.user))
            .or(self.own.as_ref().map(|(id, user)| (id.as_str(), user)))
    }

    /// Saved servers Relay has not connected to in this run.
    fn waiting(&self) -> Vec<Saved> {
        self.saved
            .iter()
            .filter(|saved| self.server(&saved.server_id).is_none())
            .cloned()
            .collect()
    }

    /// Off the page for good: no placeholder waits for it either.
    pub fn remove_server(&mut self, server_id: &str) -> Option<Bootstrap> {
        self.saved.retain(|saved| saved.server_id != server_id);
        let index = self
            .servers
            .iter()
            .position(|known| known.server_id == server_id)?;
        if let Some(guild) = Ids::existing(&self.ids, Kind::Community, server_id) {
            for connection in self.connections.values_mut() {
                if connection
                    .members
                    .as_ref()
                    .is_some_and(|v| v.guild == guild)
                {
                    connection.members = None;
                }
            }
        }
        Some(self.servers.remove(index))
    }

    pub fn servers(&self) -> &[Bootstrap] {
        &self.servers
    }

    pub fn server(&self, server_id: &str) -> Option<&Bootstrap> {
        self.servers
            .iter()
            .find(|known| known.server_id == server_id)
    }

    /// The server behind a guild snowflake.
    pub fn server_of_guild(&self, guild_snowflake: &str) -> Option<&Bootstrap> {
        let server_id = Ids::relay_id(&self.ids, Kind::Community, guild_snowflake)?;
        self.server(&server_id)
    }

    /// The signed-in person as the client's own user, or `None` while Relay
    /// has no login at all.
    pub fn own_user(&mut self, now_ms: u64) -> Option<Value> {
        let (server_id, user) = self
            .identity()
            .map(|(id, user)| (id.to_owned(), user.clone()))?;
        let scope = Scope {
            server_id: &server_id,
            own_user_id: &user.id,
            now_ms,
        };
        Some(world::own_user(&scope, &mut self.ids, &user))
    }

    /// One server as a guild, before the area hooks have run on it.
    pub fn guild(&mut self, server_id: &str, now_ms: u64) -> Option<Value> {
        let bootstrap = self
            .servers
            .iter()
            .find(|known| known.server_id == server_id)?;
        let scope = Scope {
            server_id: &bootstrap.server_id,
            own_user_id: &bootstrap.user.id,
            now_ms,
        };
        Some(world::guild(&scope, &mut self.ids, bootstrap))
    }

    /// GUILD_CREATE discards the client's member list and triggers another
    /// subscription. GUILD_SYNC applies a snapshot without that teardown.
    pub fn publish_snapshot(
        &mut self,
        guild: Value,
        initial: bool,
        now_ms: u64,
        online: &dyn Fn(&str, &str) -> bool,
    ) {
        let guild_id = guild["id"].as_str().unwrap_or_default().to_owned();
        let print = print_of(&guild);
        let known = !initial
            && self.snapshots.get(&guild_id).is_some_and(|last| {
                last.print == print
                    && last.sent == self.sent
                    && now_ms.saturating_sub(last.at_ms) < SNAPSHOT_AGAIN_MS
            });
        if !known {
            self.dispatch(&Dispatch {
                event: if initial {
                    "GUILD_CREATE"
                } else {
                    "GUILD_SYNC"
                },
                data: guild,
            });
        }
        let mut updates = Vec::new();
        for (&conn, connection) in &mut self.connections {
            let Some(view) = &mut connection.members else {
                continue;
            };
            if view.guild != guild_id {
                continue;
            }
            if initial {
                connection.members = None;
                continue;
            }
            // Revalidate the channel against the latest snapshot. Never
            // replay 'sync: true', which would recursively refresh the guild.
            let ranges: Vec<_> = view
                .pages
                .iter()
                .map(|p| &p.data["ops"][0]["range"])
                .collect();
            let request = serde_json::json!({"subscriptions":{view.guild.clone():{
                "member_list_channels":{view.channel.clone():ranges}
            }}});
            let servers = &self.servers;
            let pages = lazy::answer(
                &request,
                &mut self.ids,
                now_ms,
                &|id| {
                    servers
                        .iter()
                        .find(|s| s.server_id == id)
                        .map(|s| (s.server_id.as_str(), s))
                },
                online,
            );
            if pages.is_empty() {
                connection.members = None;
                continue;
            }
            for (page, old) in pages.iter().zip(&view.pages) {
                if page != old {
                    updates.push((conn, page.clone()));
                }
            }
            view.pages = pages;
        }
        for (conn, page) in updates {
            self.dispatch_to(conn, &page);
        }
        // The list of members is not part of the snapshot.
        if known {
            if let Some(last) = self.snapshots.get_mut(&guild_id) {
                last.sent = self.sent;
            }
        } else {
            let sent = self.sent;
            self.snapshots
                .insert(guild_id, Snapshot { print, sent, at_ms: now_ms });
        }
    }

    // Gateway

    /// The page opened a gateway connection.
    pub fn open(&mut self, conn: Conn) -> std::io::Result<()> {
        let (session, hello) = Session::open();
        self.connections.insert(
            conn,
            Connection {
                session,
                inflate: Inflate::new()?,
                members: None,
            },
        );
        self.put(conn, vec![hello], 0, &|_, _| true)
            .into_iter()
            .for_each(drop);
        Ok(())
    }

    pub fn closed(&mut self, conn: Conn) {
        self.connections.remove(&conn);
    }

    pub fn connections(&self) -> impl Iterator<Item = Conn> + '_ {
        self.connections.keys().copied()
    }

    /// A text frame from the page.
    pub fn text(
        &mut self,
        conn: Conn,
        text: &str,
        now_ms: u64,
        online: &dyn Fn(&str, &str) -> bool,
    ) -> Vec<Asked> {
        let Some(connection) = self.connections.get_mut(&conn) else {
            return Vec::new();
        };
        let outs = connection.session.on_frame(text);
        self.put(conn, outs, now_ms, online)
    }

    /// A binary (compressed) frame from the page.
    pub fn binary(
        &mut self,
        conn: Conn,
        bytes: &[u8],
        now_ms: u64,
        online: &dyn Fn(&str, &str) -> bool,
    ) -> Vec<Asked> {
        let Some(connection) = self.connections.get_mut(&conn) else {
            return Vec::new();
        };
        let outs = match connection.inflate.feed(bytes) {
            Ok(text) if text.is_empty() => Vec::new(),
            Ok(text) => connection.session.on_frame(&text),
            // The stream cannot be picked up again. The client reconnects.
            Err(_) => connection.session.server_lost(),
        };
        self.put(conn, outs, now_ms, online)
    }

    /// The token was accepted. `ready` is READY's `d` after the area hooks.
    pub fn ready(&mut self, conn: Conn, ready: Value) {
        let Some(connection) = self.connections.get_mut(&conn) else {
            return;
        };
        let outs = connection.session.ready(ready);
        self.put(conn, outs, 0, &|_, _| true)
            .into_iter()
            .for_each(drop);
    }

    /// The token was not accepted: the client signs the account out.
    pub fn reject(&mut self, conn: Conn) {
        let Some(connection) = self.connections.get_mut(&conn) else {
            return;
        };
        let outs = connection.session.reject();
        self.put(conn, outs, 0, &|_, _| true)
            .into_iter()
            .for_each(drop);
    }

    /// READY's `d` for everything that is signed in, before the area hooks.
    /// `None` while Relay has no login at all. With a login but no connected
    /// server every joined server is a placeholder.
    pub fn build_ready(&mut self, session_id: &str, now_ms: u64) -> Option<Value> {
        let own = self.own_user(now_ms)?;
        let server_ids: Vec<String> = self
            .servers
            .iter()
            .map(|known| known.server_id.clone())
            .collect();
        let mut guilds: Vec<Value> = server_ids
            .iter()
            .filter_map(|server_id| self.guild(server_id, now_ms))
            .collect();
        // Placeholders come last, so the guilds line up with `servers()`.
        let (server_id, user) = self
            .identity()
            .map(|(id, user)| (id.to_owned(), user.clone()))?;
        let scope = Scope {
            server_id: &server_id,
            own_user_id: &user.id,
            now_ms,
        };
        let member = world::user(&scope, &mut self.ids, &user);
        for saved in self.waiting() {
            guilds.push(world::placeholder_guild(
                &mut self.ids,
                &saved.server_id,
                &saved.name,
                member.clone(),
                now_ms,
            ));
        }
        Some(world::ready(session_id, own, guilds))
    }

    /// An event for every connection that has had its READY.
    pub fn dispatch(&mut self, dispatch: &Dispatch) {
        let conns: Vec<Conn> = self.connections.keys().copied().collect();
        for conn in conns {
            self.dispatch_to(conn, dispatch);
        }
    }

    /// An event for one connection. Dropped before its READY.
    pub fn dispatch_to(&mut self, conn: Conn, dispatch: &Dispatch) {
        let Some(connection) = self.connections.get_mut(&conn) else {
            return;
        };
        let outs = connection.session.dispatch(dispatch);
        self.sent += 1;
        self.put(conn, outs, 0, &|_, _| true)
            .into_iter()
            .for_each(drop);
    }

    /// Relay lost every server connection: the client shows "reconnecting".
    pub fn server_lost(&mut self) {
        let conns: Vec<Conn> = self.connections.keys().copied().collect();
        for conn in conns {
            if let Some(connection) = self.connections.get_mut(&conn) {
                let outs = connection.session.server_lost();
                self.put(conn, outs, 0, &|_, _| true)
                    .into_iter()
                    .for_each(drop);
            }
        }
    }

    fn put(
        &mut self,
        conn: Conn,
        outs: Vec<Out>,
        now_ms: u64,
        online: &dyn Fn(&str, &str) -> bool,
    ) -> Vec<Asked> {
        let mut asked = Vec::new();
        for out in outs {
            match out {
                Out::Text(text) => self.effects.push(Effect::Frame { conn, text }),
                Out::Close { code, reason } => {
                    self.effects.push(Effect::Close { conn, code, reason });
                    self.connections.remove(&conn);
                }
                Out::Identify { token, .. } => asked.push(Asked::Identify { conn, token }),
                Out::Op { op, data } if op == OP_LAZY_REQUEST => {
                    asked.extend(self.lazy(conn, &data, now_ms, online));
                }
                Out::Op { op, data } if op == OP_REQUEST_GUILD_COUNTS => {
                    let counts = self.guild_counts(&data, online);
                    self.dispatch_to(conn, &counts);
                }
                Out::Op { op, data } => asked.push(Asked::Op { conn, op, data }),
            }
        }
        asked
    }

    /// Op 14: member list windows are answered here, guild syncs go back to
    /// the host so the area hooks can run on them.
    fn lazy(
        &mut self,
        conn: Conn,
        data: &Value,
        now_ms: u64,
        online: &dyn Fn(&str, &str) -> bool,
    ) -> Vec<Asked> {
        let servers = &self.servers;
        let dispatches = lazy::answer(
            data,
            &mut self.ids,
            now_ms,
            &|server_id| {
                servers
                    .iter()
                    .find(|known| known.server_id == server_id)
                    .map(|known| (known.server_id.as_str(), known))
            },
            online,
        );
        let mut asked = Vec::new();
        for saved in self.waiting() {
            let wanted = Ids::existing(&self.ids, Kind::Community, &saved.server_id)
                .and_then(|guild| data.get("subscriptions")?.get(guild.as_str()));
            if wanted.and_then(|wanted| wanted.get("sync")) == Some(&Value::Bool(true)) {
                asked.push(Asked::Load {
                    server_id: saved.server_id,
                });
            }
        }
        if let Some(connection) = self.connections.get_mut(&conn) {
            connection.remember_view(data, &dispatches);
        }
        for dispatch in dispatches {
            if dispatch.event == "GUILD_SYNC" {
                let server_id = dispatch
                    .data
                    .get("id")
                    .and_then(Value::as_str)
                    .and_then(|guild| Ids::relay_id(&self.ids, Kind::Community, guild));
                if let Some(server_id) = server_id {
                    asked.push(Asked::GuildSync {
                        conn,
                        server_id,
                        guild: dispatch.data,
                    });
                }
            } else {
                self.dispatch_to(conn, &dispatch);
            }
        }
        asked
    }

    /// Op 15: member and online counts for the guilds the client names.
    fn guild_counts(&self, data: &Value, online: &dyn Fn(&str, &str) -> bool) -> Dispatch {
        let counts: Vec<Value> = data
            .get("guild_ids")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter_map(|guild| {
                let server = self.server_of_guild(guild)?;
                let online_count = server
                    .members
                    .iter()
                    .filter(|member| online(&server.server_id, &member.id))
                    .count();
                Some(serde_json::json!({
                    "guild_id": guild,
                    "member_count": server.members.len(),
                    "online_count": online_count
                }))
            })
            .collect();
        Dispatch {
            event: "GUILD_COUNTS_UPDATE",
            data: serde_json::json!({ "counts": counts }),
        }
    }

    // Deferred HTTP answers

    /// A ticket for an answer that arrives later.
    pub fn defer(&mut self, now_ms: u64) -> Ticket {
        let ticket = self.next_ticket;
        self.next_ticket += 1;
        self.tickets.insert(ticket, now_ms + TICKET_TIMEOUT_MS);
        Ticket(ticket)
    }

    /// Answer a deferred request. A ticket that already expired or was
    /// answered is ignored.
    pub fn complete(&mut self, ticket: Ticket, response: Response) {
        if self.tickets.remove(&ticket.0).is_some() {
            self.effects.push(Effect::Answer { ticket, response });
        }
    }

    /// Answer every request that came at `since_ms` or later and is still open:
    /// the server they wait for cannot be reached.
    pub fn fail_since(&mut self, since_ms: u64, now_ms: u64, response: &Response) {
        let mut open: Vec<u64> = self
            .tickets
            .iter()
            // One with more time than usual is kept for later on purpose.
            .filter(|(_, deadline)| {
                (since_ms + TICKET_TIMEOUT_MS..=now_ms + TICKET_TIMEOUT_MS).contains(*deadline)
            })
            .map(|(ticket, _)| *ticket)
            .collect();
        open.sort_unstable();
        for ticket in open {
            self.complete(Ticket(ticket), response.clone());
        }
    }

    /// Give a request more time than the usual limit, counted from now.
    pub fn extend(&mut self, ticket: Ticket, until_ms: u64) {
        if let Some(deadline) = self.tickets.get_mut(&ticket.0) {
            *deadline = (*deadline).max(until_ms);
        }
    }

    /// Answer every ticket that waited too long with 504. Returns the time of
    /// the next expiry, if any ticket is still open.
    pub fn expire(&mut self, now_ms: u64) -> Option<u64> {
        let mut late: Vec<u64> = self
            .tickets
            .iter()
            .filter(|(_, deadline)| **deadline <= now_ms)
            .map(|(ticket, _)| *ticket)
            .collect();
        late.sort_unstable();
        for ticket in late {
            self.tickets.remove(&ticket);
            self.effects.push(Effect::Answer {
                ticket: Ticket(ticket),
                response: Response::error(504, "RELAY_TIMEOUT", "Relay did not answer in time."),
            });
        }
        self.tickets.values().copied().min()
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
