// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/NewMessageAnnouncer.tsx

use base::{tr, Id};
use css::NewMessageAnnouncer as styles;
use state::notification::message_notification_preview::build_message_notification_body;
use state::user::nickname_utils::get_nickname;
use state::{messaging_messages, users, Channel, Message};
use std::rc::Rc;
use ui_base::accessibility::accessibility;
use view::prelude::*;

const ANNOUNCE_INTERVAL_MS: i32 = 1500;

/// Tells screen readers of new messages, together when several come within a moment.
#[component]
pub fn NewMessageAnnouncer(channel: Rc<Channel>, following: bool) -> Node {
    let enabled = accessibility().screen_reader_announce_new_messages() && following;
    messaging_messages().version();
    let messages = messaging_messages().get_messages(channel.id);
    let newest = messages.last().filter(|_| messages.ready).map(|message| message.id);
    let last_seen = use_ref(|| None::<Id>);
    let pending = use_ref(Vec::<Rc<Message>>::new);
    let timer = use_ref(|| None::<Timer>);
    let announcement = use_state(|| Str::EMPTY);
    use_effect((newest, enabled, messages.version, channel.id), move || {
        let previous = last_seen.replace(newest);
        let Some((previous, newest)) = previous.zip(newest).filter(|_| enabled) else { return };
        if newest <= previous {
            return;
        }
        let me = users().current_user_id();
        let is_new = |message: &&Rc<Message>| message.id > previous && Some(message.author.id) != me && !message.is_blocked();
        pending.update(|pending| pending.extend(messages.messages().iter().filter(is_new).cloned()));
        if pending.with(Vec::is_empty) || timer.with(Option::is_some) {
            return;
        }
        timer.set(Some(Timer::after(ANNOUNCE_INTERVAL_MS, move || {
            ui_base::utils::later(timer.take());
            let pending = pending.replace(Vec::new());
            let Some(latest) = pending.last() else { return };
            let author_name = get_nickname(&latest.author, channel.guild_id, Some(channel.id));
            let message_text = build_message_notification_body(latest, true);
            announcement.set(if pending.len() == 1 {
                tr!("{author_name}: {message_text}", author_name, message_text)
            } else {
                tr!(
                    "{count, plural, one {# new message} other {# new messages}}, latest from {author_name}: {message_text}",
                    count = pending.len(),
                    author_name,
                    message_text
                )
            });
        })));
    });
    use_effect((), move || move || drop(timer.take()));
    jsx! {
        <span className={styles::srOnly} aria-live="polite" aria-atomic={true} data-flx="channel.new-message-announcer">
            {if enabled { announcement.get() } else { Str::EMPTY }}
        </span>
    }
}
