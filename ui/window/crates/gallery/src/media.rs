// SPDX-License-Identifier: AGPL-3.0-or-later

//! What stands below the messages of `gallery/texts/media.json`, one scene for each.

use base::wire;
use area_media::embeds::poll::Poll;
use area_media::message::message_attachments::MessageAttachments;
use area_media::viewer::media_viewer_modal::MediaViewerModal;
use serde_json::{json, Map, Value};
use state::Message;
use std::rc::Rc;
use ui::action_menu::ContextMenu;
use view::prelude::*;

fn all() -> Map<String, Value> {
    let origin = dom::window().location().origin().unwrap_or_default();
    let texts = include_str!("../../../gallery/texts/media.json").replace("\"@/", &format!("\"{origin}/"));
    serde_json::from_str(&texts).expect("messages of the gallery")
}

pub fn names() -> Vec<String> {
    all().keys().cloned().collect()
}

fn message(name: &str) -> Message {
    let mut message = json!({
        "id": "9000000000000000001", "channel_id": "3000000000000000001", "type": 0, "flags": 0, "content": "",
        "timestamp": "2026-01-02T03:04:05.000Z", "pinned": false, "mention_everyone": false,
        "author": {"id": "1000000000000000001", "username": "alex", "discriminator": "0001", "flags": 0},
    });
    let more = all().remove(name);
    for (name, value) in more.iter().filter_map(Value::as_object).flatten() {
        message[name] = value.clone();
    }
    Message::new(&serde_json::from_value::<wire::Message>(message).expect("a message of the gallery"))
}

/// The community and channel that something was forwarded from.
fn fill_stores() {
    let id = "5000000000000000001";
    let channel = json!({"id": "3000000000000000001", "guild_id": id, "type": 0, "name": "general"});
    let guild = json!({
        "id": id, "properties": {"id": id, "name": "Home", "owner_id": "1"}, "channels": [channel.clone()],
        "emojis": [], "stickers": [], "members": [], "roles": [], "joined_at": "2026-01-02T03:04:05.000Z",
    });
    let guild: wire::GuildReady = serde_json::from_value(guild).expect("a community");
    let channel: wire::Channel = serde_json::from_value(channel).expect("a channel");
    state::guilds().handle_guild_create(&guild);
    state::channels().handle_channel_create(&channel);
}

#[component]
pub fn Shown(name: Str) -> Node {
    let message = use_memo(name.clone(), move || {
        area_media::register();
        crate::menus::start();
        crate::markdown::fill();
        fill_stores();
        Rc::new(message(&name))
    });
    // What is open is kept outside of the scene.
    use_effect((), || || area_media::media::media_viewer::media_viewer().close());
    let delete = Callback::new(|_: bool| crate::log("delete"));
    let poll = message.poll.clone().map(|poll| jsx!(<Poll message={&message} poll={poll} />));
    jsx! { <>{poll}<MessageAttachments message={message} handleDelete={Some(delete)} /><MediaViewerModal /><ContextMenu /></> }
}
