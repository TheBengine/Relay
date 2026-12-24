// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageActionMenu.tsx

//! The lines of a message's menu, in the groups and the order in which `MessageContextMenu` shows them.

use super::message_action_bar::create_thread_icon;
use super::message_action_utils::*;
use base::constants::channel_constants::message_states;
use base::tr;
use state::messaging::message_commands;
use state::slots::{self, ReportMessage};
use state::input::keybind_commands::KeybindCommand;
use state::{input_keybind, saved_messages, Message};
use std::rc::Rc;
use ui::action_menu::context_menu_icons::*;
use ui::action_menu::{menu_group, MenuData, MenuEntry};
use ui::keybind_hint::KeybindHint;
use view::prelude::*;

#[derive(Default)]
pub struct MessageMenuLines {
    pub interaction: Vec<MenuEntry>,
    pub utility: Vec<MenuEntry>,
    pub danger: Vec<MenuEntry>,
    pub id: Vec<MenuEntry>,
}

pub struct Asked<'a> {
    pub message: &'a Rc<Message>,
    pub may: Option<&'a MessagePermissions>,
    pub on_close: &'a Callback,
    pub on_delete: &'a Callback<bool>,
    pub hide_reply: bool,
    pub copies_text: bool,
}

fn keys(command: KeybindCommand) -> Node {
    jsx! { <KeybindHint combo={input_keybind().get_by_action(command).combo} /> }
}

/// Follows the voice while the menu is open.
pub fn use_speech() -> slots::Speech {
    let now = use_state(|| untracked(speech));
    use_effect((), move || Timer::every(100, move || now.set(speech())));
    now.get()
}

impl Asked<'_> {
    /// `run` with the message, then the menu closes.
    fn then_close<F: Fn(&Rc<Message>) + 'static>(&self, run: F) -> impl Fn() + use<F> {
        let (message, on_close) = (Rc::clone(self.message), self.on_close.clone());
        move || untracked(|| {
            run(&message);
            on_close.run();
        })
    }

    /// The menu closes first, for what opens a window; is told of Shift.
    fn after_close<F: Fn(&Rc<Message>, bool) + 'static>(&self, run: F) -> impl Fn(MouseEvent) + use<F> {
        let (message, on_close) = (Rc::clone(self.message), self.on_close.clone());
        move |event: MouseEvent| untracked(|| {
            on_close.run();
            run(&message, event.shift_key());
        })
    }

    /// For a message that was sent.
    pub fn lines(&self, speech: slots::Speech) -> MessageMenuLines {
        MessageMenuLines { interaction: self.interaction(), utility: self.utility(speech), danger: self.danger(), id: self.id() }
    }

    fn is_interactive(&self) -> bool {
        self.message.is_user_message() && !self.message.is_client_system_message()
    }

    /// Polls of Relay do not end, so nothing here ends them.
    fn interaction(&self) -> Vec<MenuEntry> {
        let message = self.message;
        let may_edit = message.is_current_user_author()
            && message.is_user_message()
            && message.message_snapshots.is_none()
            && message.poll.is_none();
        let reply = self.may.filter(|may| may.can_send_messages && self.is_interactive() && !self.hide_reply).map(|may| {
            let (message, channel, on_close) = (message.clone(), may.channel.clone(), self.on_close.clone());
            let press = move |event: MouseEvent| untracked(|| {
                reply_from_event(&message, Some(&channel), &event);
                on_close.run();
            });
            MenuEntry::action(tr!("Reply"), press).icon(jsx! { <ReplyIcon size={20} /> }).shortcut(keys(KeybindCommand::MessageReply))
        });
        let forward = self.may.filter(|may| may.can_forward_message && self.is_interactive()).map(|may| {
            let (message, channel, on_close) = (message.clone(), may.channel.clone(), self.on_close.clone());
            let press = move || untracked(|| {
                on_close.run();
                request_message_forward(message.clone(), Some(channel.clone()));
            });
            MenuEntry::action(tr!("Forward"), press).icon(jsx! { <ForwardIcon size={20} /> }).shortcut(keys(KeybindCommand::MessageForward))
        });
        let create_thread = self.may.filter(|may| may.can_create_thread).map(|may| {
            let about = (may.channel.clone(), Some(message.clone()));
            let press = move || slots::OPEN_CREATE_THREAD.call(about.clone());
            MenuEntry::action(tr!("Create thread"), press).icon(create_thread_icon(20))
        });
        menu_group![
            may_edit.then(|| {
                MenuEntry::action(tr!("Edit message"), self.then_close(|message| start_message_edit(message)))
                    .icon(jsx! { <EditMessageIcon size={20} /> })
                    .shortcut(keys(KeybindCommand::MessageEdit))
            }),
            reply,
            forward,
            create_thread,
        ]
    }

    fn utility(&self, speech: slots::Speech) -> Vec<MenuEntry> {
        let message = self.message;
        let content = get_effective_content(message);
        let is_saved = saved_messages().is_saved(message.id);
        let spoken = message.clone();
        menu_group![
            (self.copies_text && !content.is_empty()).then(|| {
                MenuEntry::action(tr!("Copy text"), self.then_close(|message| request_copy_message_text(message)))
                    .icon(jsx! { <CopyMessageTextIcon size={20} /> })
                    .shortcut(keys(KeybindCommand::MessageCopyText))
            }),
            (message.is_user_message() && self.may.is_some_and(|may| may.can_pin_message)).then(|| {
                let label = if message.pinned { tr!("Unpin message") } else { tr!("Pin message") };
                MenuEntry::action(label, self.after_close(request_message_pin))
                    .icon(jsx! { <PinIcon size={20} /> })
                    .shortcut(keys(KeybindCommand::MessagePin))
            }),
            self.is_interactive().then(|| {
                let label = if is_saved { tr!("Remove bookmark") } else { tr!("Bookmark message") };
                MenuEntry::action(label, self.then_close(move |message| set_message_bookmark(message, !is_saved)))
                    .icon(jsx! { <BookmarkIcon size={20} filled={is_saved} /> })
                    .shortcut(keys(KeybindCommand::MessageBookmark))
            }),
            (!self.may.is_some_and(|may| may.is_previewing)).then(|| {
                MenuEntry::action(tr!("Mark as unread"), self.then_close(|message| request_mark_message_unread(message)))
                    .icon(jsx! { <MarkAsUnreadIcon size={20} /> })
                    .shortcut(keys(KeybindCommand::MessageMarkUnread))
            }),
            (speech.is_ready && !content.trim().is_empty()).then(|| {
                let (label, icon) = if speech.is_speaking {
                    (tr!("Stop speaking"), jsx! { <StopSpeakingIcon size={20} /> })
                } else {
                    (tr!("Speak message"), jsx! { <SpeakMessageIcon size={20} /> })
                };
                MenuEntry::action(label, move || request_speak_message(&spoken)).icon(icon).shortcut(keys(KeybindCommand::MessageSpeak)).stays_open()
            }),
        ]
    }

    fn danger(&self) -> Vec<MenuEntry> {
        let on_delete = self.on_delete.clone();
        let report = |message: &Rc<Message>, _| {
            slots::REPORT_MESSAGE.call(ReportMessage { message: message.clone(), on_finish: None });
        };
        menu_group![
            self.may.is_some_and(|may| may.can_delete_message).then(|| {
                MenuEntry::action(tr!("Delete message"), self.after_close(move |_, shift| on_delete.call(shift)))
                    .icon(jsx! { <DeleteIcon size={20} /> })
                    .shortcut(keys(KeybindCommand::MessageDelete))
                    .danger()
            }),
            message_commands::can_report_message(self.message).then(|| {
                MenuEntry::action(tr!("Report message"), self.after_close(report))
                    .icon(jsx! { <ReportMessageIcon size={20} /> })
                    .danger()
            }),
        ]
    }

    fn id(&self) -> Vec<MenuEntry> {
        menu_group![state::user_settings().developer_mode().then(|| {
            MenuEntry::action(tr!("Debug message"), self.after_close(|message, _| slots::MESSAGE_DEBUG.call(message.clone())))
                .icon(jsx! { <DebugMessageIcon size={20} /> })
        })]
    }

    /// For one that could not be sent.
    pub fn failed(&self) -> MenuData {
        if self.message.state != message_states::FAILED {
            return Vec::new();
        }
        vec![
            menu_group![MenuEntry::action(tr!("Try again"), self.then_close(|message| retry_message(message)))
                .icon(jsx! { <RetryIcon size={20} /> })],
            menu_group![MenuEntry::action(tr!("Delete message"), self.then_close(|message| delete_failed_message(message)))
                .icon(jsx! { <DeleteIcon size={20} /> })
                .danger()],
        ]
    }
}
