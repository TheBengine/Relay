// SPDX-License-Identifier: AGPL-3.0-or-later

//! The parts of the column of messages; what is copied and which message gets the focus, on what
//! `gallery/texts/copying.txt` makes up.

use crate::{log, markdown, Scene};
use area_messages::list::channel_message_focus_target::*;
use area_messages::list::new_messages_bar::NewMessagesBar;
use area_messages::list::placeholder_specs::use_message_list_placeholder_specs;
use area_messages::list::scroll_filler_skeleton::ScrollFillerSkeleton;
use base::Id;
use shared::messaging::message_plaintext_copy_utils::build_message_plaintext_copy_text;
use shared::messaging::message_selection_copy_utils::build_message_selection_copy_text_for_range;
use state::Message;
use std::rc::Rc;
use view::prelude::*;

pub const SCENES: &[Scene] = &[
    ("list/copy-selection-0", || copied_selections(0)),
    ("list/copy-selection-1", || copied_selections(1)),
    ("list/copy-selection-2", || copied_selections(2)),
    ("list/copy-message-0", || copied_messages(0)),
    ("list/copy-message-1", || copied_messages(1)),
    ("list/copy-message-2", || copied_messages(2)),
    ("list/focus-target", focus_targets),
    ("list/skeleton", || jsx! {
        <><Skeleton id={Id(3000000000000000001)} spacing={16.0} /><Skeleton id={Id(1467000000000000123)} spacing={0.0} /></>
    }),
    ("list/skeleton-compact", || jsx! {
        <>
            <Skeleton id={Id(3000000000000000001)} compact={true} spacing={0.0} />
            <Skeleton id={Id(42)} compact={true} avatars={true} spacing={4.0} />
        </>
    }),
    ("list/new-messages-bar", || jsx! { <>{bar(12, true)}{bar(1234, true)}</> }),
];

#[component]
fn Skeleton(id: Id, compact: bool, avatars: bool, spacing: f64) -> Node {
    jsx! { <ScrollFillerSkeleton specs={use_message_list_placeholder_specs(id, compact, avatars, spacing)} /> }
}

fn bar(count: u32, estimated: bool) -> Node {
    jsx! {
        <NewMessagesBar unreadCount={count} oldestUnreadMessageTimestamp={1769942520000.0} isEstimated={estimated}
            onJumpToOldestUnread={Callback::new(|()| log("oldest"))} onJumpToNewMessages={Callback::new(|()| log("new"))} />
    }
}

fn field(of: &JsValue, name: &str) -> JsValue {
    js_sys::Reflect::get(of, &name.into()).unwrap_or(JsValue::UNDEFINED)
}
fn number(of: &JsValue, name: &str) -> f64 {
    field(of, name).as_f64().unwrap_or(f64::NAN)
}
fn json(value: &JsValue) -> String {
    js_sys::JSON::stringify(value).map(String::from).unwrap_or_default()
}
fn quoted(text: Option<String>) -> String {
    json(&text.map_or(JsValue::NULL, JsValue::from))
}

/// A row for each number, with what `answer` makes of what the function `name` made up from it.
fn told(name: &str, part: u32, count: u32, answer: impl Fn(JsValue) -> String) -> Node {
    let made = js_sys::Function::new_no_args(include_str!("../../../gallery/texts/copying.txt"));
    let made = made.call0(&JsValue::NULL).expect("the function runs");
    let make: js_sys::Function = field(&made, name).unchecked_into();
    let rows = (1..=count).map(|n| {
        let seed = part * count + n;
        let answer = answer(make.call1(&JsValue::NULL, &seed.into()).expect("it makes something up"));
        jsx! { <div key={seed.to_string()}>{seed.to_string()}<p>{answer}</p></div> }
    });
    let rows: Vec<Node> = rows.collect();
    jsx! { <>{rows}</> }
}

fn copied_selections(part: u32) -> Node {
    told("page", part, 700, |page| {
        let plaintexts = field(&page, "plaintexts");
        let plaintext = |id: Id| field(&plaintexts, &id.to_string()).as_string();
        let get: Option<&dyn Fn(Id) -> Option<String>> = if plaintexts.is_null() { None } else { Some(&plaintext) };
        let (root, range) = (field(&page, "root").unchecked_into(), field(&page, "range").unchecked_into());
        quoted(build_message_selection_copy_text_for_range(&root, &range, get))
    })
}

fn copied_messages(part: u32) -> Node {
    markdown::use_known();
    told("message", part, 500, |message| {
        let message: base::wire::Message = serde_json::from_str(&json(&message)).expect("a message");
        quoted(build_message_plaintext_copy_text(&Rc::new(Message::new(&message))))
    })
}

fn focus_targets() -> Node {
    told("places", 0, 800, |places| {
        let candidates = js_sys::Array::from(&field(&places, "candidates"));
        let candidates = candidates.iter().map(|of| MessageFocusCandidate {
            message_id: field(&of, "messageId").as_string().and_then(|id| Id::parse(&id)).expect("an id"),
            top: number(&of, "top"),
            bottom: number(&of, "bottom"),
            height: number(&of, "height"),
        });
        let candidates: Vec<_> = candidates.collect();
        let (top, bottom) = (number(&places, "top"), number(&places, "bottom"));
        let found = [
            resolve_bottommost_focusable_message_id(&candidates, top, bottom),
            resolve_topmost_focusable_message_id(&candidates, top, bottom),
        ];
        format!("[{}]", found.map(|id| quoted(id.map(|id| id.to_string()))).join(","))
    })
}
