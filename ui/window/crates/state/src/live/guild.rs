// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/events/*.ts

#[allow(unused_imports)] // a store's own method goes first
use crate::channel::awaited::*;
#[allow(unused_imports)]
use crate::live::awaited::*;
use crate::live::news::{tell, News};
use crate::slots::{Toast, TOAST};
use crate::*;
use base::wire::{self, GuildReady};
use base::Id;
use host::gateway::{connection, event, GuildSubscription};
use std::collections::BTreeMap;
use std::rc::Rc;

fn should_treat_guild_create_as_unavailable(data: &GuildReady) -> bool {
    data.unavailable.or(false)
        || data.channels.value().is_none()
        || data.members.value().is_none()
        || data.roles.value().is_none()
        || data.emojis.value().is_none()
}

/// `is_sync`: `GUILD_SYNC`, the answer to a subscription.
pub(super) fn handle_guild_create(data: &Rc<GuildReady>, is_sync: bool) {
    let id = data.id;
    if should_treat_guild_create_as_unavailable(data) {
        handle_guild_delete(&event::GuildDelete { id, unavailable: true, unavailable_hidden: false });
        return;
    }
    guild_availability().set_guild_available(id);
    if !is_sync || data.degraded.is_present() {
        guild_availability().set_guild_degraded(id, data.degraded.or(false));
    }
    guilds().handle_guild_create(data);
    guild_count().handle_guild_create(data);
    if !is_sync {
        member_sidebar().handle_guild_create(id);
        user_profile().handle_guild_create();
    }
    thread_guilds().handle_guild(data);
    channels().handle_guild_create(data);
    if let Some(threads) = data.threads.value() {
        channel_threads().ingest_guild_threads(id, threads);
    }
    guild_members().handle_guild_create(data, is_sync);
    //LATER guild_read_state().handle_guild_create(data);
    presence().handle_guild_create(data);
    tell(News::GuildCreated(data.clone()));
    //LATER messaging_messages().handle_guild_create(data);
    //LATER read_states().handle_guild_create(data);
    if let Some(emojis) = data.emojis.value().filter(|emojis| !emojis.is_empty()) {
        emoji().handle_guild_emoji_updated(id, emojis);
    }
    if let Some(stickers) = data.stickers.value().filter(|stickers| !stickers.is_empty()) {
        emoji_sticker().handle_guild_stickers_update(id, stickers);
    }
    guild_list().handle_guild(id, false);
    emoji_sticker().handle_guild_update(id, data.stickers.value().map(|all| &all[..]));
    tell(News::GuildChanged(id));
    emoji().handle_guild_update(id, data.emojis.value().map(|all| &all[..]));
    permission().handle_guild();
    user_guild_settings().handle_guild_create(data);
    guild_verification().handle_guild_create(id);
    member_search().handle_guild_create(id);
    tell(News::PlacesChanged);
    if !is_sync && selected_guild().selected_guild_id() == Some(id) {
        let wanted = GuildSubscription { active: Some(true), sync: Some(true), ..Default::default() };
        connection().update_subscriptions(&BTreeMap::from([(id, wanted)]));
    }
}

pub(super) fn handle_guild_update(data: &wire::Guild) {
    let id = data.id;
    guild_availability().set_guild_available(id);
    guilds().handle_guild_update(data);
    guild_list().handle_guild(id, false);
    emoji_sticker().handle_guild_update(id, None);
    tell(News::GuildChanged(id));
    emoji().handle_guild_update(id, None);
    permission().handle_guild();
    guild_verification().handle_guild_update(id);
    tell(News::PlacesChanged);
}

pub(super) fn handle_guild_delete(data: &event::GuildDelete) {
    let (id, unavailable) = (data.id, data.unavailable);
    let ended_visit = guilds().get_guild(id).filter(|_| !unavailable);
    guild_availability().set_guild_degraded(id, false);
    guild_availability().handle_guild_availability(id, unavailable, data.unavailable_hidden);
    guilds().handle_guild_delete(data);
    guild_list().handle_guild_delete(id, unavailable);
    member_search().handle_guild_delete(id);
    guild_members().handle_guild_delete(id);
    guild_count().handle_guild_delete(id);
    channel_member_count().handle_guild_delete(id);
    //LATER guild_read_state().handle_guild_delete(data);
    guild_verification().handle_guild_delete(id);
    thread_guilds().handle_guild_delete(id, unavailable);
    channels().handle_guild_delete(id);
    emoji_sticker().handle_guild_delete(id);
    emoji().handle_guild_delete(id);
    permission().handle_guild();
    invites().handle_guild_delete(id);
    presence().handle_guild_delete(id);
    tell(News::GuildGone { guild_id: id, unavailable });
    member_sidebar().handle_guild_delete(id);
    //LATER messaging_messages().handle_guild_unavailable(id, unavailable);
    messaging_messages().handle_cleanup();
    //LATER mention_feed().handle_guild_delete(id);
    user_profile().handle_guild_delete(unavailable);
    tell(News::PlacesChanged);
    if let Some(visit) = ended_visit.filter(|guild| guild.visiting) {
        if !guild_visits().consume_ended_by_user(id) && TOAST.is_filled() {
            let text = base::tr!("You're no longer previewing {community}.", community = format!("\u{2068}{}\u{2069}", visit.name));
            TOAST.call(Toast { kind: "info", text });
        }
    }
}

pub(super) fn handle_guild_health_update(data: &event::GuildHealth) {
    if guilds().get_guild(data.guild_id).is_some() {
        guild_availability().set_guild_degraded(data.guild_id, data.degraded);
    }
}

fn roles_changed(guild_id: Id) {
    permission().handle_guild_role(guild_id);
    //LATER guild_read_state().handle_guild_update(guild_id);
}

pub(super) fn handle_guild_role_create(data: &event::GuildRole) {
    guilds().handle_guild_role_create(data);
    member_sidebar().handle_guild_storage_identity_change(data.guild_id);
    roles_changed(data.guild_id);
}

pub(super) fn handle_guild_role_update(data: &event::GuildRole) {
    guilds().handle_guild_role_update(data);
    member_sidebar().handle_guild_storage_identity_change(data.guild_id);
    roles_changed(data.guild_id);
}

pub(super) fn handle_guild_role_delete(data: &event::GuildRoleDelete) {
    guilds().handle_guild_role_delete(data);
    guild_members().handle_guild_role_delete(data.guild_id, data.role_id);
    channels().handle_guild_role_delete(data);
    member_sidebar().handle_guild_storage_identity_change(data.guild_id);
    roles_changed(data.guild_id);
}

pub(super) fn handle_guild_role_update_bulk(data: &event::GuildRoles) {
    if !data.roles.is_empty() {
        guilds().handle_guild_role_update_bulk(data);
        member_sidebar().handle_guild_storage_identity_change(data.guild_id);
    }
    roles_changed(data.guild_id);
}

pub(super) fn handle_passive_updates(data: &Rc<event::PassiveUpdates>) {
    let changed_channels = channels().handle_passive_last_message_updates(data.guild_id, &data.channels);
    //LATER read_states().handle_passive_last_message_updates(&data.channels, Some(data.guild_id));
    //LATER messaging_messages().handle_passive_last_message_updates(&data.channels);
    if changed_channels {
        tell(News::PlacesChanged);
    }
    let some = |empty: Option<bool>| empty == Some(false);
    if some(data.voice_states.value().map(Vec::is_empty)) || some(data.stage_counts.value().map(Vec::is_empty)) {
        tell(News::PassiveVoice(data.clone()));
    }
}
