// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the inbox button opens: unread channels, bookmarks and mentions.
//! Left out: the other accounts above them, which only the desktop app of the source knows.

pub mod channel_source_preview;
pub mod inbox_message_header;
pub mod inbox_popout;
pub mod recent_mentions_content;
pub mod saved_message_missing_card;
pub mod saved_messages_content;
pub mod unread_channel_card;
pub mod unread_channel_previews;
pub mod unread_channels_content;

pub use channel_source_preview::ChannelSourcePreview;
pub use inbox_message_header::InboxMessageHeader;
pub use inbox_popout::InboxPopout;

use base::Id;
use shared::confirm_modal::ConfirmModal;
use shared::messaging::message_navigator::{go_to_message, MessageJumpOptions};
use state::notification::inbox::InboxTab;
use state::notification::inbox_commands::{close_inbox_and_focus_message, mark_all_inbox_channels_as_read};
use state::read_state::read_state_commands::ack;
use state::slots::{self, ConfirmWithCheckbox};
use state::{inbox, mention_feed, read_states, saved_messages};
use ui::checkbox::Checkbox;
use ui::commands::modal_commands;
use ui::ButtonVariant;
use view::prelude::*;

pub fn register() {
    slots::INBOX_POPOUT.fill(|()| jsx! { <InboxPopout /> });
    slots::MARK_INBOX_READ.fill(|everything| {
        if everything {
            mark_all_inbox_channels_as_read();
        } else if let Some(channel) = untracked(first_unread_channel) {
            ack(channel, true, true);
        }
    });
    unread_channel_previews::register();
    slots::CONFIRM_WITH_CHECKBOX.fill(confirm_with_checkbox);
}

/// The first unread channel of the open tab.
fn first_unread_channel() -> Option<Id> {
    let is_unread = |id: &Id| read_states().has_unread(*id);
    match inbox().selected_tab() {
        InboxTab::UnreadChannels => {
            read_states().get_channel_ids().into_iter().find(|id| read_states().is_unread_or_mentioned(*id))
        }
        InboxTab::Bookmarks => saved_messages().saved_messages().iter().map(|message| message.channel_id).find(is_unread),
        InboxTab::Mentions => mention_feed().recent_mentions().iter().map(|message| message.channel_id).find(is_unread),
    }
}

fn confirm_with_checkbox(asked: ConfirmWithCheckbox) {
    modal_commands::push(move || {
        let ConfirmWithCheckbox { confirm, checkbox, on_primary } = asked.clone();
        let variant = if confirm.primary_variant == "danger" { ButtonVariant::Danger } else { ButtonVariant::Primary };
        let choice = move |(checked, on_change): (bool, Callback<bool>)| jsx! {
            <Checkbox checked={checked} onChange={on_change}
                data-flx="inbox.inbox-commands.mark-all-inbox-channels-as-read.checkbox">{checkbox.clone()}</Checkbox>
        };
        let on_primary = move |checked: bool| {
            on_primary(checked);
            None
        };
        jsx! {
            <ConfirmModal title={confirm.title} description={confirm.description} primaryText={confirm.primary_text}
                primaryVariant={variant} onPrimary={Callback::new(on_primary)} checkbox={Callback::new(choice)} />
        }
    });
}

pub(crate) fn jump_to_message(channel_id: Id, message_id: Id) {
    go_to_message(channel_id, message_id, MessageJumpOptions::default());
    close_inbox_and_focus_message(channel_id, message_id);
}

/// Whether a list is scrolled so far that more should come.
pub(crate) fn is_near_end(event: &AnyEvent) -> bool {
    let Some(target) = event.current_target().dyn_into::<HtmlElement>().ok() else { return false };
    let end = dom::scroll_top(&target) + f64::from(target.offset_height());
    end / f64::from(target.scroll_height()) > 0.8
}
