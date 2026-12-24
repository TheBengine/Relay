// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/utils/AddFriendsToGroupModalUtils.ts and channel/components/alerts/GroupDmRecipientErrorModalUtils.tsx

use super::group_requests::{block_if_account_limited, create_invite, handle_account_limited_error, one_day, show_generic_error_modal};
use base::constants::api_error_codes::api_error_codes as codes;
use base::{tr, Id};
use host::http::Error;
use host::log::Logger;
use state::app::runtime_config::runtime_config;
use state::channel::{group_dm_utils, private_channel_commands};
use state::channels;
use ui::commands::text_copy_commands;
use view::prelude::*;

const LOGGER: Logger = Logger::new("AddFriendsToGroupModalUtils");
const MS_PER_DAY: f64 = 86_400_000.0;

fn show_group_recipient_add_failed_modal(error: &Error) {
    if handle_account_limited_error(error) {
        return;
    }
    let message = if error.has_code(codes::MAX_GROUP_DM_RECIPIENTS) {
        tr!("This group is full. Remove someone before adding more people.")
    } else if error.has_code(codes::RATE_LIMITED) {
        tr!("You're going too fast. Wait a moment and try again.")
    } else {
        tr!("Couldn't add this friend to the group. Please try again.")
    };
    show_generic_error_modal(tr!("Couldn't add to group"), message);
}

fn show_group_invite_create_failed_modal(error: &Error) {
    if !handle_account_limited_error(error) {
        show_generic_error_modal(tr!("Couldn't create invite link"), tr!("Couldn't generate an invite link. Please try again."));
    }
}

#[derive(Clone, Copy)]
pub struct AddFriendsToGroupModalLogic {
    channel_id: Id,
    pub selected_user_ids: State<Vec<Id>>,
    pub search_query: State<Str>,
    pub invite_link: State<Option<Str>>,
    pub is_adding: State<bool>,
    pub is_generating_invite: State<bool>,
    /// The code of the invite, and until when it works.
    invite: Ref<Option<(Str, f64)>>,
}

pub fn use_add_friends_to_group_modal_logic(channel_id: Id) -> AddFriendsToGroupModalLogic {
    AddFriendsToGroupModalLogic {
        channel_id,
        selected_user_ids: use_state(Vec::new),
        search_query: use_state(Str::default),
        invite_link: use_state(|| None),
        is_adding: use_state(|| false),
        is_generating_invite: use_state(|| false),
        invite: use_ref(|| None),
    }
}

impl AddFriendsToGroupModalLogic {
    pub fn current_member_ids(self) -> Vec<Id> {
        channels().get_channel(self.channel_id).map(|channel| channel.recipient_ids.to_vec()).unwrap_or_default()
    }
    pub fn remaining_slots_count(self) -> usize {
        group_dm_utils::get_group_dm_remaining_slots(channels().get_channel(self.channel_id).as_deref())
    }

    pub fn toggle(self, user_id: Id) {
        let most = rx::untracked(|| self.remaining_slots_count());
        self.selected_user_ids.update(|selected| match selected.iter().position(|id| *id == user_id) {
            Some(at) => drop(selected.remove(at)),
            None if selected.len() < most => selected.push(user_id),
            None => {}
        });
    }

    pub fn add_friends(self) {
        if block_if_account_limited() {
            return;
        }
        self.is_adding.set(true);
        let selected = rx::untracked(|| self.selected_user_ids.get());
        // All are asked at once; the last answer ends it.
        let left = std::rc::Rc::new(std::cell::Cell::new(selected.len()));
        for user_id in selected {
            let left = left.clone();
            view::spawn(async move {
                if let Err(error) = private_channel_commands::add_recipient(self.channel_id, user_id).await {
                    LOGGER.error(format!("Failed to add recipient {user_id}: {error}"));
                    show_group_recipient_add_failed_modal(&error);
                }
                left.set(left.get().saturating_sub(1));
                if left.get() == 0 {
                    rx::batch(|| {
                        self.selected_user_ids.set(Vec::new());
                        self.is_adding.set(false);
                    });
                }
            });
        }
        if left.get() == 0 {
            self.is_adding.set(false);
        }
    }

    pub async fn generate_invite(self) -> Option<Str> {
        self.is_generating_invite.set(true);
        let now = base::time::now();
        let known = self.invite.get().filter(|(_, expires_at)| *expires_at > now);
        let code = match known {
            Some((code, _)) => Ok(code),
            None => create_invite(self.channel_id, one_day()).await.map(|invite| invite.code),
        };
        let link = match code {
            Ok(code) => {
                let link: Str = format!("{}/{code}", rx::untracked(|| runtime_config().invite_endpoint())).into();
                if self.invite.get().is_none_or(|(known, _)| known != code) {
                    self.invite.set(Some((code, now + MS_PER_DAY)));
                }
                self.invite_link.set(Some(link.clone()));
                Some(link)
            }
            Err(error) => {
                LOGGER.error(format!("Failed to generate invite: {error}"));
                show_group_invite_create_failed_modal(&error);
                None
            }
        };
        self.is_generating_invite.set(false);
        link
    }

    pub async fn generate_or_copy_invite(self) -> bool {
        let link = match rx::untracked(|| self.invite_link.get()) {
            Some(link) => Some(link),
            None => self.generate_invite().await,
        };
        let Some(link) = link else { return false };
        let copied = text_copy_commands::copy(&link, true).await;
        if !copied {
            show_generic_error_modal(tr!("Failed to copy invite link"), tr!("Try again in a moment."));
        }
        copied
    }
}
