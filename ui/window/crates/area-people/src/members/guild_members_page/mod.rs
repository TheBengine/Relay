// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/GuildMembersPage.tsx

// A Relay community does not know when or how somebody joined (`relayOffers('member_dates')` is never true). So the
// columns and filters for that and the order by it, which the source hides, are not here.

mod member_table_row;
mod members_table;
mod members_table_view;
mod roles_filter_menu_content;
mod search_api;

use shared::channel_view_scaffold::ChannelViewScaffold;
use super::awaiting::{use_document_title, ChannelPageHeaderTitle};
use base::{texts, tr, Id};
use icons::UsersIcon;
use members_table_view::MembersTableView;
use state::slots::{self, ChannelHeader};
use state::{guilds, users};
use view::prelude::*;

#[component]
pub fn GuildMembersPage(guild_id: Id) -> Node {
    let guild = guilds().get_guild(guild_id);
    let view_account_key = users().view_account_key().unwrap_or_default();
    use_document_title([Some(tr!(texts::MEMBERS)), guild.map(|guild| guild.name.clone())].into_iter().flatten().collect());
    let left_content = jsx! { <ChannelPageHeaderTitle icon={UsersIcon::ICON} label={tr!(texts::MEMBERS)} /> };
    let header = slots::CHANNEL_HEADER.call(ChannelHeader { left: left_content, hide_pins: true, ..Default::default() });
    jsx! {
        <ChannelViewScaffold header={header} chatArea={jsx! { <MembersTableView key={view_account_key} guildId={guild_id} /> }} />
    }
}
