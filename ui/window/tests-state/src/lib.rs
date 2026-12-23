// SPDX-License-Identifier: AGPL-3.0-or-later

//! The whole of `state` in a real browser, driven by `run.mjs`: the way an app starts it, against a real server.

use base::{Id, Permissions};
use host::gateway::connection;
use host::session::session;
use router::{Route, Router};
use serde_json::{json, Value};
use state::live::{on_news, News};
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
    navigation().initialize(Router::new(pages(), "none"));
    started.err().map(|why| why.to_string())
}

#[wasm_bindgen]
pub fn go(path: &str) {
    router::transition_to(path);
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
        "selected": [ids(selected_guild().selected_guild_id()), ids(selected_channel().current_channel_id())],
        "news": NEWS.with_borrow(|news| json!(news)),
    })
    .to_string()
}
