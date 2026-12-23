// SPDX-License-Identifier: AGPL-3.0-or-later

//! The whole of `state` in a real browser, driven by `run.mjs`: the way an app starts it, against a real server.

use base::{Id, Permissions};
use host::gateway::connection;
use host::session::session;
use router::{Route, Router};
use serde_json::{json, Value};
use state::live::{on_news, News};
use state::messaging::message_commands::{self, SendMessageParams};
use state::messaging::message_submit_utils::{create_optimistic_message, MessageSubmitData};
use state::permissions::permission::On;
use state::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

thread_local! { static NEWS: RefCell<BTreeMap<String, u32>> = RefCell::default(); }

#[wasm_bindgen(start)]
fn main() {
    view::dom::show_panics();
}

fn pages() -> Route {
    let guild = Route::new("guild").path("/channels/:guildId");
    let channel = Route::new("channel").path("/channels/:guildId/:channelId");
    Route::new("root").children([guild, channel, Route::new("none")])
}

/// What an app does when it opens. Answers with what went wrong.
#[wasm_bindgen]
pub async fn start() -> Option<String> {
    on_news(|news: &News| {
        let text = format!("{news:?}");
        let name = text.split(['(', ' ']).next().unwrap_or_default().to_string();
        NEWS.with_borrow_mut(|all| *all.entry(name).or_default() += 1);
    });
    let started = state::start().await;
    slots::WINDOW_IS_FOCUSED.fill(|()| true);
    navigation().initialize(Router::new(pages(), "none"));
    started.err().map(|why| why.to_string())
}

#[wasm_bindgen]
pub fn go(path: &str) {
    router::transition_to(path);
}

/// The messages that are kept of a channel, and what the marks say about it.
#[wasm_bindgen]
pub fn channel(id: &str) -> String {
    let id = Id::parse(id).unwrap_or_default();
    let messages: Vec<Value> = messaging_messages()
        .get_messages(id)
        .messages()
        .iter()
        .map(|message| {
            let reactions = message_reactions().get_message_reactions(message.id);
            let reactions: Vec<_> = reactions.iter().map(|reaction| json!([reaction.emoji.name, reaction.count, reaction.me.or(false)])).collect();
            json!([message.id.to_string(), message.author.username, message.content, reactions])
        })
        .collect();
    json!({
        "messages": messages,
        "unread": read_states().has_unread(id),
        "mentions": read_states().get_mention_count(id),
        "last": ids(read_states().last_message_id(id)),
    })
    .to_string()
}

fn id(text: &str) -> Id {
    Id::parse(text).unwrap_or_default()
}

/// The newest page of a channel, as the page of the channel asks for it.
#[wasm_bindgen]
pub async fn load(channel: String) -> bool {
    message_commands::fetch_messages(id(&channel), None, None, 50, None, Default::default()).wait().await.is_ok()
}

/// What the text field does: the message stands there at once, and the queue sends it. Answers what the list says right after.
#[wasm_bindgen]
pub fn send(to: String, text: String) -> String {
    let channel_id = id(&to);
    let nonce = Id(1_585_219_570_220_660_001 + base::time::now() as u64 % 1_000_000_000);
    let data = MessageSubmitData {
        channel_id,
        content: text.clone().into(),
        nonce,
        current_user: users().current_user().unwrap_or_else(|| wasm_bindgen::throw_str("nobody is signed in")),
        referenced_message: None,
        reply_mentioning: None,
        poll: None,
    };
    message_commands::create_optimistic(channel_id, &create_optimistic_message(&data, Vec::new()));
    let shown = messaging_messages().get_messages(channel_id).messages().last().map(|last| format!("{} {}", last.state, last.content));
    message_commands::send(channel_id, SendMessageParams { content: text.into(), nonce, ..Default::default() });
    shown.unwrap_or_default()
}
#[wasm_bindgen]
pub async fn edit(channel: String, message: String, text: String) -> bool {
    message_commands::edit(id(&channel), id(&message), Some(text.into()), None, None, None).await.is_some()
}
#[wasm_bindgen]
pub async fn remove(channel: String, message: String) -> bool {
    message_commands::remove(id(&channel), id(&message)).wait().await.is_ok()
}
#[wasm_bindgen]
pub fn ack(channel: String) {
    state::read_state::read_state_commands::ack(id(&channel), true, false);
}

/// Sends something to the server; the answer comes as an event.
#[wasm_bindgen]
pub async fn request(method: String, path: String, body: String) -> Option<String> {
    let request = match &*method {
        "POST" => host::http::post(path),
        "PATCH" => host::http::patch(path),
        "PUT" => host::http::put(path),
        _ => host::http::delete(path),
    };
    let body = serde_json::from_str::<Value>(&body).unwrap_or_default();
    request.json(&body).done().await.err().map(|error| error.to_string())
}

#[wasm_bindgen]
pub async fn logout() {
    session().logout(true).await;
}

fn ids(id: Option<Id>) -> Value {
    json!(id.map(|id| id.to_string()))
}

#[wasm_bindgen]
pub fn state() -> String {
    let me = users().current_user();
    let all = guilds().get_guilds();
    let of_guild = all.iter().map(|guild| {
        let channels: Vec<Value> = channels()
            .get_guild_channels(guild.id)
            .iter()
            .map(|channel| {
                let may = permission().can(Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES, On::Channel(channel.id));
                json!([channel.id.to_string(), channel.name, may])
            })
            .collect();
        let members = guild_members().get_members(guild.id);
        let members: Vec<_> = members.iter().map(|member| member.user.id.to_string()).collect();
        json!({ "id": guild.id.to_string(), "name": guild.name, "channels": channels, "members": members })
    });
    json!({
        "initialization": format!("{:?}", initialization().state()),
        "ready": connection().ready.get(),
        "me": me.map(|me| me.username.clone()),
        "guilds": of_guild.collect::<Vec<_>>(),
        "private": channels().get_private_channels().len(),
        "hydrated": user_settings().is_hydrated(),
        "theme_of_product": runtime_config().product_name(),
        "status": local_presence().status(),
        "status_setting": user_settings().status(),
        "selected": [ids(selected_guild().selected_guild_id()), ids(selected_channel().current_channel_id())],
        "news": NEWS.with_borrow(|news| json!(news)),
    })
    .to_string()
}

/// Compared with the source by `sanitize.mjs`.
#[wasm_bindgen]
pub fn sanitize(url: &str) -> String {
    messaging::tracking_url_sanitizer::sanitize_tracking_url(url)
}
