// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelSearchResults.tsx, channel_search_results/SearchResultRowClick.ts
// and search/components/alerts/SearchResultOpenFailedModal.tsx

//! Going from something found to where it stands, also in a direct message that was closed.

use base::{tr, Id};
use host::http::Error;
use state::messaging::channel_textarea_focus_utils::{focus_channel_textarea_after_navigation, focus_message_after_jump};
use state::messaging::message_commands::{self, FetchMessagesOptions, JumpToMessageOptions};
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands;
use state::channel::private_channel_commands;
use state::{channels, Channel, Message};
use std::rc::Rc;
use ui::dialogs::alerts::show_generic_error_modal;
use view::prelude::*;
use view::web::Element;

/// The channel, and whether it was put into the list only for this.
async fn ensure_ready(target: &Channel) -> Result<(Rc<Channel>, bool), Option<Error>> {
    let known = |id: Id| rx::untracked(|| channels().get_channel(id));
    if let Some(channel) = known(target.id) {
        return Ok((channel, false));
    }
    if target.is_dm() {
        let recipient = target.recipient_ids.first().copied().ok_or(None)?;
        let opened = private_channel_commands::ensure_dm_channel_response(recipient).await.map_err(Some)?;
        return Ok((known(opened.id).unwrap_or_else(|| Rc::new(Channel::new(&opened))), false));
    }
    channels().handle_channel_create(&target.to_wire());
    Ok((known(target.id).unwrap_or_else(|| Rc::new(target.clone())), true))
}

fn failed(channel: &Channel, inserted: bool) {
    if inserted {
        channels().handle_channel_delete(&channel.to_wire());
    }
    show_open_failed();
}

fn show_open_failed() {
    let message = tr!("That message is gone, or you lost access to the conversation.");
    show_generic_error_modal(Some(tr!("Couldn't open search result")), message);
}

pub fn open_channel(target: Rc<Channel>, on_close: impl FnOnce() + 'static) {
    view::spawn(async move {
        let Ok((channel, inserted)) = ensure_ready(&target).await else { return show_open_failed() };
        let options = FetchMessagesOptions { throw_on_error: true, ..Default::default() };
        let limit = base::constants::limit_constants::MAX_MESSAGES_PER_CHANNEL;
        if message_commands::fetch_messages(channel.id, None, None, limit, None, options).wait().await.is_err() {
            return failed(&channel, inserted);
        }
        navigation_commands::select_channel(channel.guild_id, Some(channel.id), None, NavigationMode::Push);
        on_close();
        focus_channel_textarea_after_navigation(channel.id);
    });
}

pub fn jump_to(target: Rc<Channel>, message: &Message) {
    let message_id = message.id;
    view::spawn(async move {
        let Ok((channel, inserted)) = ensure_ready(&target).await else { return show_open_failed() };
        let jump = JumpToMessageOptions {
            channel_id: channel.id,
            message_id,
            flash: Some(true),
            throw_on_error: true,
            ..Default::default()
        };
        if message_commands::jump_to_message(jump).wait().await.is_err() {
            return failed(&channel, inserted);
        }
        let guild_id = channel.guild_id.or(Some(Id::ME));
        navigation_commands::navigate_to_message(guild_id, channel.id, message_id, NavigationMode::Push);
        focus_message_after_jump(channel.id, message_id);
    });
}

/// Not when text is marked, nor on a link, a button or a picture.
pub fn should_row_jump(event: &MouseEvent) -> bool {
    if matches!(dom::window().get_selection(), Ok(Some(selection)) if !selection.is_collapsed()) {
        return false;
    }
    let row = event.current_target();
    let mut at: Option<Element> = event.target_element();
    while let Some(element) = at.filter(|element| *element != row) {
        match element.tag_name().as_str() {
            "A" | "BUTTON" => return false,
            "IMG" if element.get_attribute("aria-hidden").as_deref() != Some("true") => return false,
            _ => at = element.parent_element(),
        }
    }
    true
}
