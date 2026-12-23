// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/devtools/utils/CommandUtils.ts

use base::constants::app_constants::FLUXERBOT_ID;
use base::constants::channel_constants::{message_states, message_types};
use base::wire::{Field, Message, User, When};
use base::{Id, Str};

/// What the window itself says in a channel; nobody else sees it.
pub fn create_system_message(channel_id: Id, content: Str) -> Message {
    let now = base::time::now();
    let id = Id::at(now);
    let author = User {
        id: Id::parse(FLUXERBOT_ID).unwrap_or(Id(0)),
        username: Field::Is("Fluxerbot".into()),
        discriminator: Field::Is("0000".into()),
        bot: Field::Is(true),
        system: Field::Is(true),
        flags: Field::Is(0),
        ..Default::default()
    };
    Message {
        id,
        channel_id,
        author: Field::Is(author),
        r#type: Field::Is(message_types::CLIENT_SYSTEM),
        flags: Field::Is(0),
        pinned: Field::Is(false),
        mention_everyone: Field::Is(false),
        content: Field::Is(content),
        timestamp: Field::Is(When::from_ms(now)),
        state: Field::Is(message_states::SENT.into()),
        nonce: Field::Is(id.to_string().into()),
        attachments: Field::Is(Vec::new()),
        ..Default::default()
    }
}
