// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/host/RelayHost.ts

//! What only Relay has: calls into its core over the window's own channel (docs/fluxer-ui/relay-channel.md).

use crate::listeners::{Listeners, Subscription};
use crate::turns::Waiting;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use view::Str;
use wasm_bindgen::prelude::*;

const TIMEOUT: f64 = 30_000.0;

/// `code` is one of `bad_request`, `unknown_method`, `not_available`, `confirmation_required`, `not_signed_in`,
/// `busy`, `failed`, `disconnected`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RelayError {
    pub code: Str,
    /// To show to the person.
    pub message: Str,
    #[serde(default)]
    pub field: Option<Str>,
}

impl RelayError {
    fn new(code: &'static str, message: &'static str) -> Self {
        Self { code: code.into(), message: message.into(), field: None }
    }
}
impl fmt::Display for RelayError {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(to, "{} ({})", self.message, self.code)
    }
}
impl std::error::Error for RelayError {}

type Answer = Result<String, RelayError>;
type Post = Rc<dyn Fn(&str)>;

#[derive(Default)]
struct Call {
    answered: Cell<bool>,
    answer: Cell<Option<Answer>>,
    waiting: Waiting,
}

struct Host {
    post: RefCell<Option<Post>>,
    next: Cell<u32>,
    calls: RefCell<HashMap<u32, Rc<Call>>>,
    topics: Listeners<(Str, Value)>,
}

rx::store! {
    fn host() -> Host = Host { post: RefCell::new(page_channel()), next: Cell::new(1), calls: RefCell::default(), topics: Listeners::new() };
}

/// Relay's window gives every page `window.ipc` before a script of the page runs; a plain browser has none.
fn page_channel() -> Option<Post> {
    if cfg!(not(target_arch = "wasm32")) {
        return None;
    }
    let window = view::dom::window();
    let get = |from: &JsValue, name: &str| js_sys::Reflect::get(from, &name.into()).ok().filter(|value| !value.is_falsy());
    // A test may give `__relayTransport` instead.
    let (channel, post) = match get(&window, "__relayTransport") {
        Some(channel) => (channel.clone(), get(&channel, "post")?),
        None => {
            let channel = get(&window, "ipc")?;
            (channel.clone(), get(&channel, "postMessage")?)
        }
    };
    let post: js_sys::Function = post.dyn_into().ok()?;

    let deliver = Closure::<dyn Fn(JsValue)>::new(|message: JsValue| {
        if let Some(text) = js_sys::JSON::stringify(&message).ok().and_then(|text| text.as_string()) {
            deliver(&text);
        }
    });
    let page = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&page, &"deliver".into(), deliver.as_ref());
    // Relay's own checks ask the core this way too (scripts/test-web-ui.py, test-stay-signed-in.py).
    let call = Closure::<dyn Fn(String, JsValue) -> js_sys::Promise>::new(|method: String, params: JsValue| {
        let params = js_sys::JSON::stringify(&params).ok().and_then(|text| text.as_string());
        wasm_bindgen_futures::future_to_promise(async move {
            let params: Value = params.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_else(|| serde_json::json!({}));
            let answer = invoke::<Value>(&method, &params).await.map_err(|error| js_sys::Error::new(&error.to_string()))?;
            js_sys::JSON::parse(&answer.to_string())
        })
    });
    let _ = js_sys::Reflect::set(&page, &"call".into(), call.as_ref());
    let _ = js_sys::Reflect::set(&window, &"__relayHost".into(), &page);
    deliver.forget();
    call.forget();
    Some(Rc::new(move |text| {
        if let Err(error) = post.call1(&channel, &text.into()) {
            web_sys::console::error_2(&"[relay] the core could not be reached".into(), &error);
        }
    }))
}

/// Whether Relay's core is there (always, in Relay's own window).
pub fn is_connected() -> bool {
    host().post.borrow().is_some()
}

/// For tests: `post` gets what would go to the core, answer with [`deliver`].
pub fn connect(post: impl Fn(&str) + 'static) {
    host().post.replace(Some(Rc::new(post)));
}

/// Asks the core. `params` is an object; `&()` when there is nothing to say.
pub async fn invoke<T: DeserializeOwned>(method: &str, params: &(impl Serialize + ?Sized)) -> Result<T, RelayError> {
    let host = host();
    let post = host.post.borrow().clone().ok_or(RelayError::new("disconnected", "Relay is not connected to this window."))?;
    let params = match serde_json::to_value(params) {
        Ok(Value::Null) => Value::Object(Default::default()),
        Ok(params) => params,
        Err(_) => return Err(RelayError::new("bad_request", "Relay could not do this.")),
    };
    let id = host.next.get();
    host.next.set(if id >= 0xffff_fff0 { 1 } else { id + 1 });
    let call = Rc::new(Call::default());
    host.calls.borrow_mut().insert(id, call.clone());
    let _gone = Forget(id);
    post(&serde_json::json!({"op": "relay.invoke", "id": id, "method": method, "params": params}).to_string());

    let late = crate::http::Abort::new();
    let _limit = crate::timers::Timer::after(TIMEOUT, {
        let late = late.clone();
        move || late.abort()
    });
    late.race(call.waiting.until(|| call.answered.get())).await;
    let text = call.answer.take().ok_or(RelayError::new("failed", "Relay did not answer in time."))??;
    serde_json::from_str(&text).map_err(|error| {
        crate::log::Logger::new("relay").error(format!("the answer to {method} has another form: {error}"));
        RelayError::new("failed", "Relay could not do this.")
    })
}

struct Forget(u32);
impl Drop for Forget {
    fn drop(&mut self) {
        host().calls.borrow_mut().remove(&self.0);
    }
}

/// Told of everything the core sends about `topic`.
pub fn on_topic(topic: &'static str, run: impl Fn(&Value) + 'static) -> Subscription {
    host().topics.add(move |(of, value)| {
        if **of == *topic {
            run(value);
        }
    })
}

/// The core's answer to a call, or an event.
pub fn deliver(text: &str) {
    #[derive(Deserialize)]
    #[serde(tag = "kind", rename_all = "lowercase")]
    enum Told {
        Result { id: u32, ok: bool, #[serde(default)] value: Option<Value>, #[serde(default)] error: Option<RelayError> },
        Event { topic: Str, #[serde(default)] value: Value },
    }
    let told = match serde_json::from_str::<Told>(text) {
        Ok(told) => told,
        Err(error) => return crate::log::Logger::new("relay").error(format!("a message of the core cannot be read: {error}")),
    };
    match told {
        Told::Event { topic, value } => host().topics.tell(&(topic, value)),
        Told::Result { id, ok, value, error } => {
            let Some(call) = host().calls.borrow_mut().remove(&id) else { return };
            let answer = if ok { Ok(value.unwrap_or_default().to_string()) } else { Err(error.unwrap_or(RelayError::new("failed", "Relay could not do this."))) };
            call.answer.set(Some(answer));
            call.answered.set(true);
            call.waiting.look_again();
        }
    }
}
