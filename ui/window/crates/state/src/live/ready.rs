// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/gateway/events/{GatewayReady,AccountReadyWork}.ts

#[allow(unused_imports)] // a store's own method goes first
use crate::live::awaited::*;
use crate::live::news::{tell, News};
use crate::user::own_profile_badges_commands;
use crate::*;
use base::wire::{self, Field};
use base::{Id, Str};
use host::account_work::{self, Phase};
use host::gateway::event::Ready;
use host::log::Logger;
use host::session::session;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const LOGGER: Logger = Logger::new("READY Handler");

thread_local! {
    static PREVIOUS_SESSION_ID: RefCell<Option<Str>> = const { RefCell::new(None) };
    /// Waits until the change of the account is over.
    static PENDING_USER_ID: Cell<Option<Id>> = const { Cell::new(None) };
}

/// The connection has looked already whether this is the account that is signed in.
pub(super) fn handle_ready(data: &Rc<Ready>) {
    let Some(account_key) = session().account_key() else {
        LOGGER.error("Gateway READY has no account context");
        return;
    };
    let session_id = data.session_id.clone();
    let previous = PREVIOUS_SESSION_ID.replace(Some(session_id.clone()));
    if previous.as_ref().is_some_and(|previous| *previous != session_id) {
        LOGGER.debug(format!("New session detected (previous: {previous:?}, current: {session_id}), clearing message state"));
        //LATER messaging_messages().handle_session_invalidated();
        member_sidebar().handle_session_invalidated();
        guild_count().handle_session_invalidated();
        channel_member_count().handle_session_invalidated();
    }

    let all = all_channels(data);
    let all: Vec<&wire::Channel> = all.iter().collect();
    let guilds_sent = &data.guilds[..];
    let is_stale = initialization().is_stale();

    guild_availability().load_unavailable_guilds(guilds_sent);
    user_note().load_notes(&data.notes.cloned().unwrap_or_default());
    user_pinned_dm().set_pinned_dms(list(&data.pinned_dms));
    relationships().load_relationships(list(&data.relationships));
    favorite_memes().load_favorite_memes(list(&data.favorite_memes));
    users().handle_gateway_ready(&account_key, &data.user, is_stale);
    users().cache_users(list(&data.users));
    guilds().handle_gateway_ready(guilds_sent);
    if let Some(settings) = data.user_settings.value() {
        user_settings().handle_gateway_ready(settings);
    }
    guild_list().handle_gateway_ready(guilds_sent);
    guild_count().handle_gateway_ready(guilds_sent);
    guild_members().handle_gateway_ready(guilds_sent, is_stale);
    member_sidebar().handle_gateway_ready();
    guild_verification().handle_gateway_ready();
    thread_guilds().handle_gateway_ready(guilds_sent);
    channels().handle_gateway_ready(&all);
    channel_threads().handle_gateway_ready(guilds_sent);
    thread_subscriptions().handle_connection_ready();
    forum_posts().handle_gateway_ready();
    //LATER forum_read_state().handle_gateway_ready();
    navigation_side_effects().handle_gateway_ready();
    tell(News::AuthSession(data.auth_session_id_hash.cloned()));
    if !is_stale {
        //LATER message_reactions().handle_gateway_ready();
        //LATER message_poll_votes().handle_gateway_ready();
    }
    emoji_sticker().handle_gateway_ready(guilds_sent);
    emoji().handle_gateway_ready(guilds_sent);
    permission().handle_gateway_ready();
    member_search().handle_gateway_ready();
    //LATER saved_messages().handle_gateway_ready();
    //LATER mention_feed().handle_gateway_ready();
    channel_pins().handle_gateway_ready();
    user_guild_settings().handle_gateway_ready(list(&data.user_guild_settings));
    web_authn_credentials().handle_gateway_ready(data.webauthn_credentials.value().map(|all| &all[..]));
    //LATER read_states().handle_gateway_ready(list(&data.read_states), &all);
    //LATER guild_read_state().handle_gateway_ready();
    presence().handle_gateway_ready(&data.user, guilds_sent, data.presences.value().map(|all| &all[..]));
    tell(News::Ready(data.clone()));
    initialization().set_ready();
    //LATER messaging_messages().handle_gateway_ready();
    schedule_account_ready_work(data.user.id);
}

fn list<T>(field: &Field<Vec<T>>) -> &[T] {
    field.value().map_or(&[], |all| all)
}

/// Direct messages, then the channels and threads of each community, which do not name it themselves.
fn all_channels(data: &Ready) -> Vec<wire::Channel> {
    let mut all = list(&data.private_channels).to_vec();
    for guild in data.guilds.iter().filter(|guild| !guild.unavailable.or(false)) {
        let of_guild = list(&guild.channels).iter().chain(list(&guild.threads));
        all.extend(of_guild.map(|channel| wire::Channel { guild_id: Field::Is(guild.id), ..channel.clone() }));
    }
    all
}

/// Without experiments, premium, operator passes, the move of passkeys and the review of content of an older window.
fn run_account_ready_work() {
    if cfg!(target_arch = "wasm32") {
        own_profile_badges_commands::refresh();
    }
}

fn schedule_account_ready_work(user_id: Id) {
    if account_work::is_suspended() {
        PENDING_USER_ID.set(Some(user_id));
        return;
    }
    PENDING_USER_ID.set(None);
    run_account_ready_work();
}

pub(super) fn start() {
    account_work::on_transition(|phase, _| match phase {
        Phase::Suspend => PENDING_USER_ID.set(None),
        Phase::Resume => {}
        Phase::Released => {
            let user_id = PENDING_USER_ID.take();
            if user_id.is_some() && session().user_id() == user_id {
                run_account_ready_work();
            }
        }
    })
    .forever();
}
