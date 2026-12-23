// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/DuplicateGroupConfirmModal.tsx

use super::unaddable_recipients_confirm_modal::confirmed;
use super::GroupDMAvatar;
use base::{tr, Id};
use css::DuplicateGroupConfirmModal as styles;
use shared::confirm_modal::ConfirmModal;
use state::channel::channel_utils;
use state::messaging::channel_textarea_focus_utils::focus_channel_textarea_after_navigation;
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands;
use state::Channel;
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::utils::short_relative_time_labels::format_short_relative_time;
use ui::utils::Work;
use ui::{FocusRing, Trans};
use view::prelude::*;

fn go_to(channel_id: Id) {
    modal_commands::pop();
    navigation_commands::select_channel(None, Some(channel_id), None, NavigationMode::Push);
    focus_channel_textarea_after_navigation(channel_id);
}

#[component]
pub fn DuplicateGroupConfirmModal(channels: Vec<Rc<Channel>>, on_confirm: Callback<(), Work>) -> Node {
    let items: Vec<Node> = channels
        .iter()
        .map(|channel| {
            let id = channel.id;
            let last_active = format_short_relative_time(channel.last_message_id.unwrap_or(id).timestamp(), false);
            let last_active: Str = if last_active.is_empty() { tr!("No activity yet") } else { last_active.into() };
            jsx! {
                <FocusRing key={id} offset={-2.0} data-flx="guild.duplicate-group-confirm-modal.description.focus-ring">
                    <button type="button" className={styles::channelItem} onClick={move || go_to(id)}
                        data-flx="guild.duplicate-group-confirm-modal.description.channel-item.channel-click.button">
                        <div className={styles::avatarWrapper} data-flx="guild.duplicate-group-confirm-modal.description.avatar-wrapper">
                            <GroupDMAvatar channel={channel.clone()} size={40} />
                        </div>
                        <div className={styles::channelDetails} data-flx="guild.duplicate-group-confirm-modal.description.channel-details">
                            <span className={styles::channelName} data-flx="guild.duplicate-group-confirm-modal.description.channel-name">
                                {channel_utils::get_dm_display_name(channel)}
                            </span>
                            <span className={styles::lastActive} data-flx="guild.duplicate-group-confirm-modal.description.last-active">{last_active}</span>
                        </div>
                    </button>
                </FocusRing>
            }
        })
        .collect();
    let description = jsx! {
        <>
            <p className={styles::description} data-flx="guild.duplicate-group-confirm-modal.description.description">
                <Trans>{tr!("You already have a group with these users. Do you really want to create a new one? That's fine too!")}</Trans>
            </p>
            {(!channels.is_empty()).then(|| jsx! {
                <div className={styles::channelList} data-flx="guild.duplicate-group-confirm-modal.description.channel-list">{items}</div>
            })}
        </>
    };
    jsx! {
        <ConfirmModal
            title={tr!("Confirm new group")}
            description={description}
            primaryText={tr!("Create new group")}
            secondaryText={tr!("Cancel")}
            onPrimary={confirmed(on_confirm)}
            disableAutoDismiss={true}
        />
    }
}
