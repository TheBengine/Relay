// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/components/MessageThreadChip.tsx

use super::prevent_shift_selection;
use super::thread_menu::open_thread_menu;
use base::{texts, tr};
use css::MessageThreadChip as styles;
use icons::{CaretRightIcon, Weight};
use state::notification::message_notification_preview::build_message_notification_body;
use state::threads::thread_navigation::open_thread_from_event;
use state::user::nickname_utils::get_nickname;
use state::{channel_threads, messaging_messages, thread_guilds, Message};
use std::rc::Rc;
use ui_base::focus_ring::FocusRing;
use view::prelude::*;

#[component]
pub fn MessageThreadChip(message: Rc<Message>) -> Node {
    if !thread_guilds().any_active() {
        return Node::Empty;
    }
    let thread = channel_threads().get_thread(message.id);
    let is_shown = |thread: &Rc<state::Channel>| {
        thread.parent_id == Some(message.channel_id) && thread_guilds().is_active(thread.guild_id)
    };
    let Some(thread) = thread.filter(is_shown) else { return Node::Empty };
    let last = thread.last_message_id.and_then(|id| messaging_messages().get_message(thread.id, id));
    let preview = match last {
        Some(last) => {
            let name = get_nickname(&last.author, thread.guild_id, Some(thread.id));
            Some(Str::from(format!("{name}: {}", build_message_notification_body(&last, false))))
        }
        None if thread.message_count() == 0 => Some(tr!("There are no recent messages in this thread.")),
        None => None,
    };
    jsx! {
        <FocusRing offset={-2.0} data-flx="threads.message-thread-chip.focus-ring">
            <button
                type="button"
                className={styles::chip}
                onMouseDown={prevent_shift_selection}
                onClick={with!((thread) move |event: MouseEvent| open_thread_from_event(&thread, event.shift_key()))}
                onContextMenu={with!((thread) move |event: MouseEvent| open_thread_menu(&event, &thread, Vec::new()))}
                data-flx="threads.message-thread-chip.chip.open"
            >
                <span className={styles::row} data-flx="threads.message-thread-chip.row">
                    <span className={styles::name} data-flx="threads.message-thread-chip.name">{thread.name.clone()}</span>
                    <span className={styles::count} data-flx="threads.message-thread-chip.count">
                        <span data-flx="threads.message-thread-chip.count-label">
                            {tr!(texts::MESSAGE_COUNT, count = thread.message_count())}
                        </span>
                        <CaretRightIcon className={css::DirectionalIcons::mirrored} size={12} weight={Weight::Bold}
                            data-flx="threads.message-thread-chip.caret" />
                    </span>
                </span>
                {preview.map(|preview| jsx! {
                    <span className={styles::preview} data-flx="threads.message-thread-chip.preview">{preview}</span>
                })}
            </button>
        </FocusRing>
    }
}
