// SPDX-License-Identifier: AGPL-3.0-or-later

//! P16: Relay's own screens, start page, voice settings.

mod auth;
mod layout;
mod relay;

use relay::components::relay_connection_bar;
use relay::components::relay_route_sign::RelayRouteSign;
use relay::guild_admin::relay_kind_mark::{RelayKindMark, RelayKindNotice};
use relay::messaging::relay_composer_notices::RelayComposerNotices;
use relay::messaging::relay_protection_mark::{RelayProtectionMark, RelayUnavailableBody};
use relay::screens;
use relay::state::relay_connection::relay_connection;
use state::slots;
use view::prelude::*;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    relay::settings::register();
    slots::START_PAGE.fill(|()| jsx! { <layout::StartPage/> });
    slots::START_RELAY.fill(|()| relay::relay_startup::start_relay());
    slots::RELAY_CONNECTION_BAR.fill(|()| jsx! { <relay_connection_bar::RelayConnectionBar/> });
    slots::RELAY_CONNECTION_ROWS.fill(|()| relay_connection().rows());
    slots::RELAY_ROUTE_SIGN.fill(|class_name| jsx! { <RelayRouteSign class_name={class_name} /> });
    slots::RELAY_GUILD_NOTICE.fill(relay_connection_bar::relay_guild_notice);
    slots::RELAY_GROUP_INVITATIONS_ROW.fill(relay::people::group_invitations_row::row);
    slots::RELAY_COMPOSER_NOTICES.fill(|(channel, guild)| jsx! { <RelayComposerNotices channel={channel} guild={guild} /> });
    slots::RELAY_PROTECTION_MARK.fill(|message| jsx! { <RelayProtectionMark message={message} /> });
    slots::RELAY_UNAVAILABLE_BODY.fill(|(message, inline)| jsx! { <RelayUnavailableBody message={message} inline={inline} /> });
    slots::RELAY_KIND_MARK.fill(|(guild, size)| jsx! { <RelayKindMark guild={guild} size={size} /> });
    slots::RELAY_KIND_NOTICE.fill(|(guild, side, margin)| jsx! { <RelayKindNotice guild={guild} side={side} margin={margin} /> });
    slots::RELAY_SOUNDS_SECTION.fill(relay::settings::sounds_section);
    slots::RELAY_ACCESS_CHECK.fill(relay::settings::access_check);
    slots::RELAY_GUILD_SETTINGS_TAB.fill(|(tab, guild)| relay::guild_admin::settings_tab(tab, guild));
    slots::OPEN_RELAY_FLOW.fill(|(kind, params)| screens::open_flow(kind, params, None));
    slots::OPEN_RELAY_SQUADS.fill(screens::open_squads);
    slots::OPEN_RELAY_SOUND_SETUP.fill(|finished| screens::open_sound_setup(move || finished.run()));
}
