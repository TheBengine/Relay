// SPDX-License-Identifier: AGPL-3.0-or-later

//! A message column whose messages, and everything else about them, a script gives as JSON (`cmd` `model {...}`);
//! oracle/scrolling.tsx shows the same with the original manager.

use crate::log;
use base::Id;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use ui_base::scroll_manager::{
    use_scroll_manager, Jump, JumpType, Location, MessageStores, MessageWindow, ScrollChannel, ScrollManager,
    ScrollManagerProps,
};
use ui_base::scroller::Scroller;
use ui_base::state::{dimension, keyboard_mode};
use view::prelude::*;
use wasm_bindgen::prelude::wasm_bindgen;

thread_local! {
    static MODEL: RefCell<Option<Model>> = const { RefCell::new(None) };
    static MANAGER: Cell<Option<ScrollManager>> = const { Cell::new(None) };
    static DEFERRED: Cell<f64> = const { Cell::new(0.0) };
}

#[derive(Clone, PartialEq)]
struct Model(JsValue);

fn field(of: &JsValue, name: &str) -> JsValue {
    js_sys::Reflect::get(of, &name.into()).unwrap_or(JsValue::UNDEFINED)
}

impl Model {
    fn is(&self, name: &str) -> bool {
        field(&self.0, name).is_truthy()
    }
    fn number(&self, name: &str) -> Option<f64> {
        field(&self.0, name).as_f64()
    }
    fn id(&self, name: &str) -> Option<Id> {
        Id::parse(&field(&self.0, name).as_string()?)
    }
    fn messages(&self) -> Vec<(Id, f64)> {
        let all: js_sys::Array = field(&self.0, "messages").unchecked_into();
        all.iter()
            .filter_map(|m| Some((Id::parse(&field(&m, "id").as_string()?)?, field(&m, "h").as_f64()?)))
            .collect()
    }
}

struct Window(Model, Vec<(Id, f64)>);

impl MessageWindow for Window {
    fn channel_id(&self) -> Id {
        self.0.id("channel").unwrap_or_default()
    }
    fn ready(&self) -> bool {
        field(&self.0 .0, "ready") != false
    }
    fn loading_more(&self) -> bool {
        self.0.is("loading")
    }
    fn has_more_before(&self) -> bool {
        self.0.is("before")
    }
    fn has_more_after(&self) -> bool {
        self.0.is("after")
    }
    fn cached(&self) -> bool {
        self.0.is("cached")
    }
    fn len(&self) -> usize {
        self.1.len()
    }
    fn id_at(&self, index: usize) -> Option<Id> {
        self.1.get(index).map(|(id, _)| *id)
    }
    fn last_is_sending(&self) -> bool {
        self.0.is("sending")
    }
    fn has(&self, id: Id) -> bool {
        self.index_of(id).is_some()
    }
    fn jump(&self) -> Jump {
        Jump {
            destination_id: self.0.id("jump"),
            destination_offset: self.0.number("offset").unwrap_or(0.0) as i64,
            ticket: self.0.number("ticket").unwrap_or(0.0) as u32,
            kind: if self.0.is("instant") { JumpType::Instant } else { JumpType::Animated },
            highlight: self.0.is("highlight"),
            landed_at_live_edge: self.0.is("landed"),
            return_message_id: self.0.id("back"),
            ..Jump::default()
        }
    }
}

struct Stores;

fn or_dash(id: Option<Id>) -> String {
    id.map_or("-".into(), |id| id.to_string())
}

impl MessageStores for Stores {
    fn fetch_messages(&self, _: Id, before: Option<Id>, after: Option<Id>, limit: u32) {
        log(format!("fetch {} {} {limit}", or_dash(before), or_dash(after)));
    }
    fn jump_to_live_edge(&self, _: Id, limit: u32) {
        log(format!("edge {limit}"));
    }
    fn clear_jump_target(&self, _: Id, clear_return_target: bool) {
        log(if clear_return_target { "clear return" } else { "clear" });
    }
    fn has_deferred_older_messages(&self, _: Id) -> bool {
        DEFERRED.get() > 0.0
    }
    fn prepend_deferred_older_messages(&self, _: Id, count: usize) {
        log(format!("prepend {count}"));
        DEFERRED.set(0.0);
    }
    fn jump_to_message(&self, _: Id, message_id: Id) {
        log(format!("jump {message_id}"));
    }
    fn set_pending_jump(&self, _: Id, message_id: Id) {
        log(format!("pending {message_id}"));
    }
    fn navigate_to_message(&self, guild_id: Option<Id>, _: Id, message_id: Id) {
        log(format!("navigate {} {message_id}", or_dash(guild_id)));
    }
    fn location(&self) -> Location {
        let model = MODEL.with_borrow(Clone::clone);
        let id = |name| model.as_ref().and_then(|model| model.id(name));
        Location { guild_id: Some(Id(7)), channel_id: id("channel"), message_id: id("at") }
    }
}

fn read(json: &str) -> Option<Model> {
    let model = Model(js_sys::JSON::parse(json).ok()?);
    DEFERRED.set(model.number("deferred").unwrap_or(0.0));
    MODEL.set(Some(model.clone()));
    Some(model)
}

/// The first model, before the page is shown.
#[wasm_bindgen]
pub fn scrolling_model(json: &str) {
    read(json);
}

#[wasm_bindgen]
pub fn scrolling_state() -> String {
    let Some(manager) = MANAGER.get() else { return String::new() };
    let channel = MODEL.with_borrow(|model| model.as_ref().and_then(|model| model.id("channel")));
    let at = channel.and_then(|channel| dimension().channel(channel));
    let at = at.map_or("none".into(), |at| format!("{}/{}/{}", at.scroll_top, at.scroll_height, at.offset_height));
    let parts = [manager.is_initialized(), manager.pin_is_at_bottom(), manager.jump_is_active(), manager.load_is_in_progress()];
    format!("{} {at}", parts.map(|part| part.to_string()).join(" "))
}

#[component]
pub fn MessagesPage() -> Node {
    let model = use_state(|| MODEL.with_borrow(Clone::clone));
    use_effect((), move || {
        Listener::new(&dom::window(), "cmd", move |e: web::CustomEvent| {
            let text = e.detail().as_string().unwrap_or_default();
            let (name, argument) = text.split_once(' ').unwrap_or((&text, ""));
            if name == "model" {
                view::flush_sync(|| model.set(read(argument)));
            } else if let Some(manager) = MANAGER.get() {
                run(manager, name, argument);
            }
        })
    });
    let Some(model) = model.get() else { return Node::default() };
    let channel = model.id("channel").unwrap_or_default();
    jsx! { <List key={channel.to_string()} model={model} /> }
}

fn run(manager: ScrollManager, name: &str, argument: &str) {
    let id = || Id::parse(argument).unwrap_or_default();
    match name {
        "to" => {
            if let Some(viewport) = manager.viewport() {
                dom::set_scroll_top(&viewport, argument.parse().unwrap_or(0.0));
            }
        }
        "bottom" => manager.scroll_set_to_bottom(argument == "smooth"),
        "focus" => manager.focus_message(id()),
        "more" => manager.load_more_for_keyboard_navigation(argument == "after"),
        "back" => manager.page_backward(argument == "smooth"),
        "forward" => manager.page_forward(argument == "smooth"),
        "cancel" => {
            let was = manager.jump_cancel();
            log(format!("cancel={was}"));
        }
        "return" => {
            let was = manager.jump_return_to_origin();
            log(format!("return={was}"));
        }
        "edit" => if argument == "on" { manager.edit_enter() } else { manager.edit_exit() },
        "resized" => manager.handle_resized(),
        "height" => {
            let (id, height) = argument.split_once(' ').unwrap_or_default();
            if let Some(element) = Id::parse(id).and_then(|id| manager.message_element(id)) {
                let _ = element.style().set_property("height", height);
            }
        }
        "keyboard" => if argument == "on" { keyboard_mode().enter(false) } else { keyboard_mode().exit() },
        _ => {}
    }
}

#[component]
fn List(model: Model) -> Node {
    let messages = model.messages();
    let channel = model.id("channel").unwrap_or_default();
    let manager = use_scroll_manager(ScrollManagerProps {
        messages: Rc::new(Window(model.clone(), messages.clone())),
        stores: Rc::new(Stores),
        channel: ScrollChannel { id: channel, guild_id: Some(Id(7)), kind: 0 },
        has_pending_unreads: model.is("unread"),
        focus_anchor_id: model.id("focus"),
        unloaded_spacer_height: 600.0,
        allow_history_fetch: true,
        on_pinned_to_bottom: Callback::new(|pinned| log(if pinned { "pinned" } else { "loose" })),
        extra_list_padding: 48.0,
        handle_jump_highlight: Callback::new(|(id, ticket)| log(format!("highlight {} {ticket}", or_dash(id)))),
    });
    MANAGER.set(Some(manager));
    let row = |height: f64| style! { "height" => px(height), "flex-shrink" => "0" };
    let unread = model.id("unread");
    jsx! {
        <div style={style! { "width" => "300px", "height" => px(model.number("height").unwrap_or(400.0)) }}>
            <Scroller handle={manager.scroller()} className="mine" onScroll={manager.on_scroll()}
                onScrollIntent={manager.on_scroll_intent()} onResize={manager.on_resize()}>
                {model.is("before").then(|| jsx! { <div style={row(600.0)} /> })}
                {messages.iter().flat_map(|(id, height)| [
                    (unread == Some(*id)).then(|| jsx! { <div key="new" id="new-messages-bar" style={row(20.0)} /> }),
                    Some(jsx! {
                        <div key={id.to_string()} id={format!("chat-messages-{channel}-{id}")} data-channel-id={channel.to_string()}
                            data-message-id={id.to_string()} style={row(*height)}>{id.to_string()}</div>
                    }),
                ]).flatten().collect::<Vec<_>>()}
                {model.is("after").then(|| jsx! { <div style={row(600.0)} /> })}
            </Scroller>
        </div>
    }
}
