// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/AccessibilityTab.tsx and appearance_tab/MessagesTab.tsx: what
// their previews have in common

use base::constants::channel_constants::message_types;
use base::wire::{self, Field};
use base::{Id, Str};
use state::messaging::messaging_message::MessageOptions;
use state::slots::{MessagesInSettings, MESSAGES_IN_SETTINGS};
use state::{channels, users, Channel, Message};
use std::rc::Rc;
use view::prelude::*;

/// Messages of the person themselves, each with how many minutes from now it is, in a channel that only exists meanwhile.
#[component]
pub fn SettingsMessages(channel_id: u64, channel_name: Str, message_id: u64, messages: Vec<(Str, f64)>, username_color: Option<Str>) -> Node {
    let author = users().current_user().map(|user| user.to_wire()).unwrap_or_else(|| wire::User {
        id: Id(channel_id - 1),
        username: Field::Is("PreviewUser".into()),
        discriminator: Field::Is("0000".into()),
        global_name: Field::Is("Preview User".into()),
        ..Default::default()
    });
    let channel = use_memo(channel_id, || wire::Channel {
        id: Id(channel_id),
        r#type: Field::Is(0),
        name: Field::Is(channel_name),
        position: Field::Is(0),
        ..Default::default()
    });
    use_effect(channel_id, with!((channel) move || {
        channels().handle_channel_create(&channel);
        Cleanup::new(move || channels().handle_channel_delete(&channel))
    }));
    let opened_at = use_ref(base::time::now).get();
    let shown = messages.into_iter().enumerate().map(|(index, (content, minutes))| {
        let message = wire::Message {
            id: Id(message_id + index as u64),
            channel_id: Id(channel_id),
            author: Field::Is(author.clone()),
            r#type: Field::Is(message_types::DEFAULT),
            content: Field::Is(content),
            timestamp: Field::Is(wire::When::from_ms(opened_at + minutes * 60_000.0)),
            ..Default::default()
        };
        Rc::new(Message::with_options(&message, MessageOptions { skip_user_cache: true, ..Default::default() }))
    });
    let messages = shown.collect::<Vec<_>>().into();
    MESSAGES_IN_SETTINGS.call(MessagesInSettings { channel: Rc::new(Channel::new(&channel)), messages, username_color })
}
