// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/InAppLinkUtils.tsx

//! What a link of the window's own does: `slots::{IN_APP_LINK, OPEN_CHANNEL, SHOW_ACCESS_DENIED}`.
//! An age or access gate is not asked beforehand (`ChannelAccessGateModal`): the channel's page shows it in place.

use base::{tr, Id};
use shared::confirm_modal::ConfirmModal;
use shared::messaging::message_navigator::{go_to_message, MessageJumpOptions};
use state::channel::link_channel_commands::{open_link_channel, OpenLinkChannelOptions};
use state::messaging::embeddable_code_link_content::{find_invite_url, find_theme_url};
use state::navigation::app_links::{is_app_protocol_url, parse_app_page_link, parse_channel_link, AppPage};
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands::{navigate_to_message, select_channel};
use state::slots::{self, InAppLink, OpenChannel};
use state::{channels, navigation};
use ui::commands::modal_commands;
use view::prelude::*;

/// `showChannelAccessDeniedModal`
pub fn show_channel_access_denied_modal() {
    modal_commands::push(|| {
        jsx! {
            <ConfirmModal
                title={tr!("Channel access denied")}
                description={tr!("You do not have access to the channel where this message was sent.")}
            />
        }
    });
}

/// Goes to a channel, or to a message in it.
pub fn open_channel(to: OpenChannel) {
    let Some(channel) = rx::untracked(|| channels().get_channel(to.channel)) else {
        return show_channel_access_denied_modal();
    };
    if open_link_channel(&channel, OpenLinkChannelOptions { skip_gate: true }) {
        return;
    }
    match (to.message, to.back) {
        (Some(message), (Some(back_message), Some(back_channel))) => {
            let back = MessageJumpOptions { return_channel_id: Some(back_channel), return_to_message_id: Some(back_message), ..Default::default() };
            go_to_message(channel.id, message, back);
        }
        (Some(message), _) => navigate_to_message(channel.guild_id, channel.id, message, NavigationMode::Push),
        (None, _) => select_channel(channel.guild_id, Some(channel.id), None, NavigationMode::Push),
    }
}

fn navigate_to_app_page(page: AppPage) {
    match page {
        AppPage::Discovery => navigation().navigate_to_discover(NavigationMode::Push),
        AppPage::Favorites => navigation().navigate_to_favorites(None, None, NavigationMode::Push),
        // Nothing is sold here.
        AppPage::DirectMessages | AppPage::Plutonium => navigation().navigate_to_dm(None, None, NavigationMode::Push),
    }
}

/// `getInAppLinkAction`; `None`: the link leaves the window.
pub fn get_in_app_link_action(link: InAppLink) -> Option<Callback> {
    let InAppLink { url, back, .. } = link;
    if let Some(target) = parse_channel_link(&url) {
        let to = OpenChannel { channel: target.channel, message: target.message, back, mention: false, shift: false };
        return Some(Callback::new(move |()| open_channel(to.clone())));
    }
    if let Some(user) = linked_user(&url) {
        return Some(Callback::new(move |()| {
            slots::OPEN_LINKED_PROFILE.call(user);
        }));
    }
    if let Some(page) = parse_app_page_link(&url) {
        return Some(Callback::new(move |()| navigate_to_app_page(page)));
    }
    let inside = if is_app_protocol_url(&url) {
        url
    } else if let Some(code) = find_invite_url(&url) {
        format!("/invite/{code}").into()
    } else {
        format!("/theme/{}", find_theme_url(&url)?).into()
    };
    Some(Callback::new(move |()| slots::OPEN_DEEP_LINK.call(inside.clone())))
}

/// `parseUserProfileUrl`
fn linked_user(url: &str) -> Option<Id> {
    let url = web::Url::new(url).ok()?;
    if !state::navigation::app_links::is_internal_channel_host(&url.host()) {
        return None;
    }
    let path = url.pathname();
    let id = path.strip_prefix("/users/")?.trim_end_matches('/');
    Id::parse(id).filter(|id| id.is_snowflake() && id.0 > 0)
}

pub(crate) fn register() {
    slots::IN_APP_LINK.fill(get_in_app_link_action);
    slots::OPEN_CHANNEL.fill(open_channel);
    slots::SHOW_ACCESS_DENIED.fill(|()| show_channel_access_denied_modal());
}
