// SPDX-License-Identifier: AGPL-3.0-or-later

//! `base` and `host` in a real browser, driven by `run.mjs`: dates as the present window writes them, and the
//! storage, the sign-in, the requests and the live connection against a real server.

use base::{time, Id};
use host::gateway::{self, connection, on_event, Event};
use host::session::session;
use host::storage::app;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

thread_local! {
    static EVENTS: RefCell<BTreeMap<String, u32>> = RefCell::default();
    static CHANNELS: RefCell<Vec<(Id, Id, String)>> = RefCell::default();
    static LOG: RefCell<Vec<String>> = RefCell::default();
}
fn log(text: impl Into<String>) {
    LOG.with(|log| log.borrow_mut().push(text.into()));
}

#[wasm_bindgen(start)]
fn start() {
    view::dom::show_panics();
}

/// Every way to write a moment, by name.
#[wasm_bindgen]
pub fn dates(at: f64, now: f64, locale: &str, hour12: bool) -> String {
    let preset = |preset| {
        json!([
            time::preset_date(at, preset, locale),
            time::preset_time(at, preset, locale, hour12, true),
            time::preset_date_time(at, preset, locale, hour12, false)
        ])
    };
    json!({
        "date_time": time::date_time(at, locale, hour12),
        "short_date": time::short_date(at, locale),
        "long_date": time::long_date(at, locale),
        "full_date": time::full_date(at, locale),
        "clock_time": time::clock_time(at, locale, hour12),
        "compact": time::compact_date_time(at, locale, hour12),
        "seconds": time::date_time_with_seconds(at, locale, hour12),
        "relative_date": time::relative_date(at, locale, hour12, now),
        "iso": preset(time::Preset::Iso),
        "dmy": preset(time::Preset::DayMonthYear),
        "mdy": preset(time::Preset::MonthDayYear),
    })
    .to_string()
}

#[wasm_bindgen]
pub fn relative(number: f64, unit: &str, locale: &str) -> String {
    time::relative(number, unit, locale, r#"{"numeric":"auto"}"#)
}

/// What the window does when it opens.
#[wasm_bindgen]
pub async fn boot() -> String {
    on_event(|event| {
        if let Event::Ready(ready) = event {
            let all = ready.guilds.iter().flat_map(|guild| {
                let channels = guild.channels.value().cloned().unwrap_or_default();
                channels.into_iter().map(|channel| (guild.id, channel.id, channel.name.value().map(|name| name.to_string()).unwrap_or_default()))
            });
            CHANNELS.with(|channels| *channels.borrow_mut() = all.collect());
        }
        let name = match event {
            Event::Unknown(name, _) => format!("UNKNOWN {name}"),
            known => known.name().to_string(),
        };
        EVENTS.with(|events| *events.borrow_mut().entry(name).or_default() += 1);
    })
    .forever();
    connection().on_live(|live| log(format!("{live:?}"))).forever();
    connection().on_problem(|problem| log(format!("{problem:?}"))).forever();
    session().on_reset(|transition| log(format!("reset {transition:?}"))).forever();
    app().start().await;
    if let Err(error) = host::instance::resolve().await {
        return format!("no server: {error}");
    }
    session().initialize().await;
    state()
}

#[wasm_bindgen]
pub fn connect() -> bool {
    connection().start()
}

#[wasm_bindgen]
pub fn state() -> String {
    let (session, live) = (session(), connection());
    json!({
        "state": format!("{:?}", session.state()),
        "user": session.user_id().map(|id| id.to_string()),
        "accounts": session.accounts().iter().map(|a| json!([a.user_id.to_string(), a.is_valid, a.user_data.as_ref().map(|d| d.username.to_string())])).collect::<Vec<_>>(),
        "degraded": app().degraded().map(|why| why.to_string()),
        "scope": app().scope().to_string(),
        "keys": app().keys(),
        "ready": live.ready.get(),
        "connected": live.connected.get(),
        "events": EVENTS.with(|events| json!(*events.borrow())),
        "log": LOG.with(|log| log.borrow().clone()),
    })
    .to_string()
}

#[wasm_bindgen]
pub fn setting(key: &str) -> Option<String> {
    app().get(key).map(|value| value.to_string())
}

#[wasm_bindgen]
pub async fn set_setting(key: String, value: String) {
    app().set(&key, value);
    app().flush().await;
}

/// The answer or the error of a request, as the window sees it.
#[wasm_bindgen]
pub async fn request(method: String, path: String, body: Option<String>) -> String {
    use host::http::{delete, get, post};
    let request = match &*method {
        "POST" => post(path),
        "DELETE" => delete(path),
        _ => get(path),
    };
    let request = match body.and_then(|body| serde_json::from_str::<Value>(&body).ok()) {
        Some(body) => request.json(&body),
        None => request,
    };
    match request.reply().await {
        Ok(reply) => json!({ "ok": reply.json() }).to_string(),
        Err(error) => json!({ "error": error.to_string(), "why": error.message.as_deref() }).to_string(),
    }
}

/// Sends bytes to a place the server named, as an upload does. Answers with the steps of the progress.
#[wasm_bindgen]
pub async fn upload(url: String, blob: web_sys::Blob) -> String {
    let steps = std::rc::Rc::new(RefCell::new(Vec::new()));
    let seen = steps.clone();
    let sent = host::http::put(url).blob(blob).without_auth().on_progress(move |done, all| seen.borrow_mut().push((done, all)));
    match sent.done().await {
        Ok(()) => json!({ "ok": *steps.borrow() }).to_string(),
        Err(error) => json!({ "error": error.to_string(), "why": error.message.as_deref() }).to_string(),
    }
}

#[wasm_bindgen]
pub async fn invoke(method: String) -> String {
    match host::relay::invoke::<Value>(&method, &json!({})).await {
        Ok(answer) => json!({ "ok": answer }).to_string(),
        Err(error) => json!({ "error": error.to_string() }).to_string(),
    }
}

#[wasm_bindgen]
pub async fn login(token: String, user_id: String) -> String {
    let Some(user_id) = Id::parse(&user_id) else { return "no id".into() };
    let done = session().login(token.into(), user_id, None).await;
    format!("{done:?}")
}

#[wasm_bindgen]
pub async fn logout() -> String {
    session().logout(true).await;
    state()
}

/// The channels of `READY`: community, id, name.
#[wasm_bindgen]
pub fn channels() -> String {
    CHANNELS.with(|channels| {
        json!(channels.borrow().iter().map(|(guild, id, name)| json!([guild.to_string(), id.to_string(), name])).collect::<Vec<_>>()).to_string()
    })
}

/// Asks for a community as it does when somebody opens one.
#[wasm_bindgen]
pub fn open_guild(guild: &str) {
    if let Some(guild) = Id::parse(guild) {
        let wanted = gateway::GuildSubscription { active: Some(true), typing: Some(true), threads: Some(true), sync: Some(true), ..Default::default() };
        connection().update_subscriptions(&BTreeMap::from([(guild, wanted)]));
    }
}
