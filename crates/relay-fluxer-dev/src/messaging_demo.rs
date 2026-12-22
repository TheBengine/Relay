//! Messaging on the demo server: runs the messaging area's plans
//! (`relay_fluxer_bridge::messaging::route`) on the demo messages, so
//! sending, editing, deleting, replies, reactions, polls, pins, typing and
//! search can be tried in the real client. A stand-in for Relay's core: no
//! encryption, nothing leaves this process.

use relay_fluxer_bridge::engine::Engine;
use relay_fluxer_bridge::messaging::events::{self, Place};
use relay_fluxer_bridge::messaging::inbox::{self, SearchArea};
use relay_fluxer_bridge::messaging::message::{self, Lookup};
use relay_fluxer_bridge::messaging::routes::{
    self, Conversation, ConversationKind, Directory, Page, Plan,
};
use relay_fluxer_bridge::messaging::{self as area, polls};
use relay_fluxer_bridge::world::{self, iso_from_ms, Scope};
use relay_fluxer_bridge::{Dispatch, Request, Response};
use relay_protocol::{Bootstrap, Message, Reaction, User};
use serde_json::{json, Value};

/// The page's origin for media URLs. The demo serves no media.
const ORIGIN: &str = "http://127.0.0.1:47800";

struct Demo<'a> {
    bootstrap: &'a Bootstrap,
    now_ms: u64,
}

impl Directory for Demo<'_> {
    fn own_user_id(&self, server_id: &str) -> Option<String> {
        (server_id == self.bootstrap.server_id).then(|| self.bootstrap.user.id.clone())
    }
    fn member(&self, server_id: &str, user_id: &str) -> Option<User> {
        (server_id == self.bootstrap.server_id)
            .then(|| {
                self.bootstrap
                    .members
                    .iter()
                    .find(|m| m.id == user_id)
                    .cloned()
            })
            .flatten()
    }
    fn channel_name(&self, server_id: &str, channel_id: &str) -> Option<String> {
        (server_id == self.bootstrap.server_id)
            .then(|| {
                self.bootstrap
                    .channels
                    .iter()
                    .find(|c| c.id == channel_id)
                    .map(|c| c.name.clone())
            })
            .flatten()
    }
    fn upload_limit(&self, _: &str) -> Option<u64> {
        Some(8 * 1024 * 1024)
    }
    fn friends_server_id(&self) -> Option<String> {
        None
    }
    fn bootstrap(&self, server_id: &str) -> Option<&Bootstrap> {
        (server_id == self.bootstrap.server_id).then_some(self.bootstrap)
    }
    fn now_ms(&self) -> u64 {
        self.now_ms
    }
    fn media_origin(&self) -> String {
        ORIGIN.into()
    }
}

impl Lookup for Demo<'_> {
    fn member(&self, user_id: &str) -> Option<User> {
        self.bootstrap
            .members
            .iter()
            .find(|m| m.id == user_id)
            .cloned()
    }
    fn channel_by_name(&self, name: &str) -> Option<String> {
        self.bootstrap
            .channels
            .iter()
            .find(|c| c.name == name)
            .map(|c| c.id.clone())
    }
    fn is_group(&self, _: &str) -> bool {
        false
    }
    fn media_origin(&self) -> &str {
        ORIGIN
    }
}

fn in_conversation(message: &Message, conversation: &Conversation) -> bool {
    match &conversation.kind {
        ConversationKind::Channel(id) => message.channel_id.as_deref() == Some(id.as_str()),
        ConversationKind::Direct(peer) => {
            message.channel_id.is_none()
                && (message.recipient_id.as_deref() == Some(peer.as_str())
                    || message.author.id == *peer)
        }
    }
}

/// `None` when the request is not messaging's, so the demo's fallback runs.
pub fn answer(
    engine: &mut Engine,
    bootstrap: &Bootstrap,
    messages: &mut Vec<Message>,
    request: &Request,
    now_ms: u64,
) -> Option<Response> {
    let demo = Demo { bootstrap, now_ms };
    let plan = area::route(request, engine.ids(), &demo)?;
    let scope = Scope {
        server_id: &bootstrap.server_id,
        own_user_id: &bootstrap.user.id,
        now_ms,
    };
    let guild = scope.guild_id(engine.ids());
    let mut dispatches = Vec::new();
    let json_of = |engine: &mut Engine, messages: &[Message], m: &Message| {
        let reply = m
            .reply_to_id
            .as_deref()
            .and_then(|id| messages.iter().find(|r| r.id == id));
        message::to_fluxer(&scope, engine.ids(), &demo, m, reply, None).unwrap_or(Value::Null)
    };
    let response = match plan {
        Plan::Now(response) => response,
        Plan::History {
            conversation,
            page,
            limit,
        } => {
            let all: Vec<&Message> = messages
                .iter()
                .filter(|m| in_conversation(m, &conversation))
                .collect();
            let at = |id: &str| all.iter().position(|m| m.id == id);
            let limit = limit as usize;
            let slice: Vec<&Message> = match page {
                Page::Newest => all.iter().rev().take(limit).rev().copied().collect(),
                Page::Oldest => all.iter().take(limit).copied().collect(),
                Page::Before(id) => {
                    let end = at(&id).unwrap_or(0);
                    all[end.saturating_sub(limit)..end].to_vec()
                }
                Page::After(id) => {
                    let start = at(&id).map_or(all.len(), |i| i + 1);
                    all[start..(start + limit).min(all.len())].to_vec()
                }
                Page::Around(id) => {
                    let middle = at(&id).unwrap_or(all.len());
                    let start = middle.saturating_sub(limit / 2);
                    all[start..(start + limit).min(all.len())].to_vec()
                }
            };
            let page: Vec<Value> = slice
                .iter()
                .rev()
                .map(|m| json_of(engine, messages, m))
                .collect();
            Response::ok(Value::Array(page))
        }
        Plan::GetMessage { message_id, .. } => match messages.iter().find(|m| m.id == message_id) {
            Some(m) => Response::ok(json_of(engine, messages, m)),
            None => Response::error(404, "UNKNOWN_MESSAGE", "Unknown message"),
        },
        Plan::Send {
            conversation,
            content,
            mentions,
            reply_to,
            nonce,
            uploads,
            saved,
        } => {
            if !uploads.is_empty() || saved.is_some() {
                return Some(Response::unsupported("files on the demo server"));
            }
            let (channel_id, recipient_id) = match &conversation.kind {
                ConversationKind::Channel(id) => (Some(id.clone()), None),
                ConversationKind::Direct(peer) => (None, Some(peer.clone())),
            };
            let sequence = messages.iter().map(|m| m.sequence).max().unwrap_or(0) + 1;
            let sent = Message {
                id: format!("m-sent-{sequence}"),
                channel_id,
                recipient_id,
                author: bootstrap.user.clone(),
                content,
                created_at: iso_from_ms(now_ms),
                sequence,
                reply_to_id: reply_to,
                mentions,
                client_id: Some(nonce),
                ..Default::default()
            };
            messages.push(sent.clone());
            let mut value = json_of(engine, messages, &sent);
            value["nonce"] = json!(sent.client_id);
            dispatches.push(events::message_event(
                "MESSAGE_CREATE",
                value.clone(),
                Some(&guild),
            ));
            Response::ok(value)
        }
        Plan::Edit {
            message_id,
            content,
            ..
        } => match messages.iter_mut().find(|m| m.id == message_id) {
            Some(m) if m.author.id == bootstrap.user.id => {
                m.content = content;
                m.edited_at = Some(iso_from_ms(now_ms));
                let edited = m.clone();
                let value = json_of(engine, messages, &edited);
                dispatches.push(events::message_event(
                    "MESSAGE_UPDATE",
                    value.clone(),
                    Some(&guild),
                ));
                Response::ok(value)
            }
            Some(_) => Response::error(403, "MISSING_PERMISSIONS", "Missing permissions"),
            None => Response::error(404, "UNKNOWN_MESSAGE", "Unknown message"),
        },
        Plan::Delete {
            conversation,
            message_id,
        } => {
            let Some(index) = messages.iter().position(|m| m.id == message_id) else {
                return Some(Response::error(404, "UNKNOWN_MESSAGE", "Unknown message"));
            };
            let removed = messages.remove(index);
            let flake = message::snowflake(&scope, engine.ids(), &removed);
            dispatches.push(events::deleted(
                &conversation.fluxer_id,
                Some(&guild),
                &flake,
            ));
            Response::no_content()
        }
        Plan::React {
            conversation,
            message_id,
            emoji,
            active,
        } => change_reaction(
            engine,
            &scope,
            messages,
            &conversation,
            &message_id,
            &guild,
            &mut dispatches,
            |reactions, own| set_reaction(reactions, &emoji, own, active),
        ),
        Plan::Vote {
            conversation,
            message_id,
            answer_ids,
        } => change_reaction(
            engine,
            &scope,
            messages,
            &conversation,
            &message_id,
            &guild,
            &mut dispatches,
            |reactions, own| {
                for index in 0..polls::MAX_OPTIONS {
                    set_reaction(reactions, &polls::vote_emoji(index), own, false);
                }
                for id in &answer_ids {
                    if *id >= 1 {
                        set_reaction(reactions, &polls::vote_emoji(*id as usize - 1), own, true);
                    }
                }
            },
        ),
        Plan::Typing { conversation } => {
            let own = scope.user_id(engine.ids(), &bootstrap.user.id);
            dispatches.extend(events::typing_started(
                &conversation.fluxer_id,
                Some(&guild),
                &[],
                &[(own, Value::Null)],
                now_ms / 1000,
            ));
            Response::no_content()
        }
        Plan::Pins { conversation } => {
            let pinned: Vec<Message> = messages
                .iter()
                .filter(|m| in_conversation(m, &conversation) && m.pinned_at.is_some())
                .cloned()
                .collect();
            let items: Vec<Value> = pinned
                .iter()
                .map(|m| json!({"message": json_of(engine, messages, m), "pinned_at": m.pinned_at}))
                .collect();
            Response::ok(json!({"items": items, "has_more": false}))
        }
        Plan::Pin {
            conversation,
            message_id,
            pinned,
        } => {
            let Some(m) = messages.iter_mut().find(|m| m.id == message_id) else {
                return Some(Response::error(404, "UNKNOWN_MESSAGE", "Unknown message"));
            };
            m.pinned_at = pinned.then(|| iso_from_ms(now_ms));
            let updated = m.clone();
            dispatches.push(events::message_event(
                "MESSAGE_UPDATE",
                json_of(engine, messages, &updated),
                Some(&guild),
            ));
            dispatches.push(events::pins_changed(
                &conversation.fluxer_id,
                Some(&guild),
                updated.pinned_at.as_deref(),
            ));
            Response::no_content()
        }
        Plan::Search(query) => {
            let hits: Vec<&Message> = messages
                .iter()
                .rev()
                .filter(|m| m.content.to_lowercase().contains(&query.text))
                .filter(|m| match &query.area {
                    SearchArea::Conversations(list) => list.iter().any(|c| in_conversation(m, c)),
                    _ => true,
                })
                .collect();
            let start = (query.page as usize - 1) * query.per_page as usize;
            let page: Vec<Value> = hits
                .iter()
                .skip(start)
                .take(query.per_page as usize)
                .map(|m| json_of(engine, messages, m))
                .collect();
            let channels: Vec<Value> = bootstrap
                .channels
                .iter()
                .filter_map(|c| {
                    let mut value = world::channel(&scope, engine.ids(), c)?;
                    value["guild_id"] = json!(guild);
                    Some(value)
                })
                .collect();
            inbox::search_response(page, channels, hits.len(), query.page, query.per_page)
        }
        Plan::Ack { entries } => {
            for entry in &entries {
                dispatches.push(events::acked(&entry.channel, &entry.message, 0));
            }
            inbox::ack_response(&entries)
        }
        Plan::Mentions { .. } => Response::ok(json!([])),
        Plan::SavedMessages { .. } => Response::ok(json!([])),
        Plan::Memes => Response::ok(json!([])),
        Plan::Previews { wants, shape } => {
            let found = wants
                .into_iter()
                .map(|want| {
                    let list: Vec<Value> = messages
                        .iter()
                        .rev()
                        .filter(|m| in_conversation(m, &want.conversation))
                        .take(want.limit as usize)
                        .map(|m| json_of(engine, messages, m))
                        .collect();
                    (want.conversation, list)
                })
                .collect();
            inbox::previews_response(shape, found)
        }
        other => {
            let name = format!("{other:?}");
            let name = name.split([' ', '(', '{']).next().unwrap_or("this");
            Response::unsupported(&format!("{name} on the demo server"))
        }
    };
    for dispatch in &dispatches {
        engine.dispatch(dispatch);
    }
    Some(response)
}

fn set_reaction(reactions: &mut Vec<Reaction>, emoji: &str, own: &str, active: bool) {
    match reactions.iter_mut().find(|r| r.emoji == emoji) {
        Some(row) => {
            row.user_ids.retain(|id| id != own);
            if active {
                row.user_ids.push(own.to_owned());
            }
        }
        None if active => reactions.push(Reaction {
            emoji: emoji.to_owned(),
            user_ids: vec![own.to_owned()],
        }),
        None => {}
    }
    reactions.retain(|r| !r.user_ids.is_empty());
}

#[allow(clippy::too_many_arguments)]
fn change_reaction(
    engine: &mut Engine,
    scope: &Scope,
    messages: &mut [Message],
    conversation: &Conversation,
    message_id: &str,
    guild: &str,
    dispatches: &mut Vec<Dispatch>,
    change: impl FnOnce(&mut Vec<Reaction>, &str),
) -> Response {
    let Some(m) = messages.iter_mut().find(|m| m.id == message_id) else {
        return Response::error(404, "UNKNOWN_MESSAGE", "Unknown message");
    };
    let before = m.reactions.clone();
    change(&mut m.reactions, scope.own_user_id);
    let after = m.reactions.clone();
    let flake = message::snowflake(scope, engine.ids(), m);
    let place = Place {
        channel_id: conversation.fluxer_id.clone(),
        guild_id: Some(guild.to_owned()),
        message_id: flake,
    };
    let ids = engine.ids();
    dispatches.extend(events::reaction_changes(
        &place,
        &before,
        &after,
        |user| scope.user_id(ids, user),
        |emoji| json!({"id": null, "name": emoji}),
    ));
    Response::no_content()
}

/// Keeps the compiler honest about the one routes item the demo names.
#[allow(dead_code)]
fn _uses(_: routes::Plan) {}
