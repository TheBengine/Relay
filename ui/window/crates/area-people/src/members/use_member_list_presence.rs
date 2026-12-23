// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/hooks/useMemberListPresence.ts, useMemberListCustomStatus.ts and useMemberListMobile.ts

use base::constants::status_constants::status_types;
use base::{Id, Str};
use state::presence::presence::is_offline_status;
use state::user::custom_status::{is_custom_status_expired, CustomStatus};
use state::{member_sidebar, presence, transient_presence};
use view::prelude::*;

/// Without a community only what is known of the person anywhere.
pub fn resolve_member_list_presence(guild_id: Option<Id>, channel_id: Id, user_id: Id) -> Str {
    if let Some(status) = guild_id.and_then(|guild| member_sidebar().get_presence(guild, channel_id, user_id)) {
        return status;
    }
    let status = presence().get_status(user_id);
    if !is_offline_status(&status) {
        return status;
    }
    transient_presence().get_transient_status(user_id).unwrap_or(Str::Static(status_types::OFFLINE))
}

pub fn use_member_list_presence(guild_id: Option<Id>, channel_id: Id, user_id: Id, enabled: bool) -> Str {
    use_computed((guild_id, channel_id, user_id, enabled), move || {
        if enabled { resolve_member_list_presence(guild_id, channel_id, user_id) } else { Str::Static(status_types::OFFLINE) }
    })
}

/// `None`: the list does not know. `Some(None)`: they have none.
pub fn use_member_list_custom_status(guild_id: Option<Id>, channel_id: Id, user_id: Id) -> Option<Option<CustomStatus>> {
    use_computed((guild_id, channel_id, user_id), move || {
        let guild_id = guild_id?;
        if member_sidebar().get_presence(guild_id, channel_id, user_id).is_some_and(|status| is_offline_status(&status)) {
            return Some(None);
        }
        let status = member_sidebar().get_custom_status(guild_id, channel_id, user_id)?;
        Some(status.filter(|status| !is_custom_status_expired(Some(status), base::time::now())))
    })
}

pub fn use_member_list_mobile(guild_id: Option<Id>, channel_id: Id, user_id: Id, enabled: bool) -> Option<bool> {
    use_computed((guild_id, channel_id, user_id, enabled), move || {
        guild_id.filter(|_| enabled).and_then(|guild| member_sidebar().is_mobile(guild, channel_id, user_id))
    })
}
