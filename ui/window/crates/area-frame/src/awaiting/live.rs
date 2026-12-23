// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/gateway/events/GatewayReady.ts

//! What the rail and the user area need of READY, until `state::live` hears the server itself. Goes away then.

use base::wire::{Channel, UserGuildSettings};
use host::gateway::{on_event, Event};
use state::*;

fn ready(data: &host::gateway::event::Ready) {
    let Some(account) = host::session::session().account_key() else { return };
    let mut all: Vec<Channel> = data.private_channels.cloned().unwrap_or_default();
    for guild in data.guilds.iter().filter(|guild| !guild.unavailable.or(false)) {
        let own = guild.channels.value().into_iter().chain(guild.threads.value()).flatten();
        all.extend(own.map(|channel| Channel { guild_id: base::wire::Field::Is(guild.id), ..channel.clone() }));
    }
    let restored = initialization().is_stale();
    guild_availability().load_unavailable_guilds(&data.guilds);
    relationships().load_relationships(data.relationships.value().map(Vec::as_slice).unwrap_or_default());
    users().handle_gateway_ready(&account, &data.user, restored);
    users().cache_users(data.users.value().into_iter().flatten());
    guilds().handle_gateway_ready(&data.guilds);
    if let Some(settings) = data.user_settings.value() {
        user_settings().handle_gateway_ready(settings);
    }
    guild_list().handle_gateway_ready(&data.guilds);
    guild_count().handle_gateway_ready(&data.guilds);
    guild_members().handle_gateway_ready(&data.guilds, restored);
    member_sidebar().handle_gateway_ready();
    guild_verification().handle_gateway_ready();
    thread_guilds().handle_gateway_ready(&data.guilds);
    channels().handle_gateway_ready(&all.iter().collect::<Vec<_>>());
    channel_threads().handle_gateway_ready(&data.guilds);
    navigation_side_effects().handle_gateway_ready();
    permission().handle_gateway_ready();
    let settings: &[UserGuildSettings] = data.user_guild_settings.value().map(Vec::as_slice).unwrap_or_default();
    user_guild_settings().handle_gateway_ready(settings);
    presence().handle_gateway_ready(&data.user, &data.guilds, data.presences.value().map(Vec::as_slice));
    initialization().set_ready();
}

pub fn start() {
    on_event(|event| {
        rx::batch(|| match event {
            Event::Ready(data) => ready(data),
            Event::UserUpdate(user) => users().handle_user_update(user, true),
            Event::GuildDelete(gone) => {
                guild_list().handle_guild_delete(gone.id, gone.unavailable);
                guilds().handle_guild_delete(gone);
            }
            Event::PresenceUpdate(update) => presence().handle_presence_update(update),
            _ => (),
        })
    })
    .forever();
    host::session::session().on_reset(|_| {
        initialization().reset();
        state::app::resettable_states::reset_all();
    })
    .forever();
}
