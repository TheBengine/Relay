// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the test writes as JavaScript objects.

use editor::composer::command_option::{CommandChoice, CommandOption};
use editor::composer::composer_insert_payload::ComposerInsertPayload;
use editor::composer::composer_offsets::ComposerInsertSpacing;
use editor::composer::slash_slot_validation::SlashSlotType;
use editor::composer::textarea_segment_manager::MentionSegmentType;
use editor::core::wide::Wide;
use js_sys::{Array, JsString, Object, Reflect};
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue};

pub fn object(entries: &[(&str, JsValue)]) -> JsValue {
    let made = Object::new();
    for (name, value) in entries {
        let _ = Reflect::set(&made, &(*name).into(), value);
    }
    made.into()
}
pub fn get(from: &JsValue, name: &str) -> JsValue {
    Reflect::get(from, &name.into()).unwrap_or(JsValue::UNDEFINED)
}
pub fn bool_of(from: &JsValue, name: &str) -> Option<bool> {
    get(from, name).as_bool()
}
pub fn wide(text: &JsValue) -> Wide {
    text.dyn_ref::<JsString>().map(Wide::from_js).unwrap_or_default()
}
fn name(from: &JsValue, name: &str) -> Rc<str> {
    get(from, name).as_string().unwrap_or_default().into()
}

pub fn payload(from: &JsValue) -> ComposerInsertPayload {
    let text = |name| wide(&get(from, name));
    match &*name(from, "kind") {
        "mention" => ComposerInsertPayload::Mention {
            mention_type: MentionSegmentType::parse(&name(from, "mentionType")).expect("a kind of mention"),
            id: name(from, "id"),
            display: text("display"),
            wire: text("wire"),
        },
        "customEmoji" => ComposerInsertPayload::CustomEmoji {
            emoji_id: name(from, "emojiId"),
            animated: bool_of(from, "animated") == Some(true),
            display: text("display"),
            wire: text("wire"),
        },
        "standardEmoji" => ComposerInsertPayload::StandardEmoji {
            name: name(from, "name"),
            surrogate: text("surrogate"),
            url: get(from, "url").as_string().map(Into::into),
            display: text("display"),
        },
        _ => ComposerInsertPayload::Text { text: text("text") },
    }
}
pub fn spacing(from: &JsValue) -> ComposerInsertSpacing {
    ComposerInsertSpacing { leading: bool_of(from, "leading"), trailing: bool_of(from, "trailing") }
}
pub fn options(from: &JsValue) -> Rc<[CommandOption]> {
    let choices = |of: &JsValue| {
        let list: Array = get(of, "choices").dyn_into().ok()?;
        Some(list.iter().map(|it| CommandChoice { name: name(&it, "name"), value: name(&it, "value") }).collect())
    };
    let option = |of: JsValue| CommandOption {
        name: name(&of, "name"),
        description: name(&of, "description"),
        kind: SlashSlotType::parse(&name(&of, "type")).expect("a kind of option"),
        required: bool_of(&of, "required") == Some(true),
        allow_empty: bool_of(&of, "allowEmpty"),
        choices: choices(&of),
    };
    from.unchecked_ref::<Array>().iter().map(option).collect()
}
