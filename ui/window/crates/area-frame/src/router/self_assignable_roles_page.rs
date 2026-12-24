// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/self_assignable_roles/SelfAssignableRolesPage.tsx

// Relay's communities never offer roles to pick (`self_assignable_role_sections` is always empty), so the page only says that.

use base::{tr, Id};
use css::ChannelPageHeaderTitle as styles;
use icons::{ShieldIcon, Weight};
use shared::ChannelViewScaffold;
use state::slots::{ChannelHeader, CHANNEL_HEADER};
use ui::dialogs::shared::StatusSlate;
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[component]
pub fn SelfAssignableRolesPage(guild_id: Id) -> Node {
    let guild = state::guilds().get_guild(guild_id);
    crate::window::use_document_title(std::iter::once(tr!("Roles")).chain(guild.map(|guild| guild.name.clone())).collect());
    let title = jsx! {
        <div className={styles::headerLeftContent} data-flx="channel.channel-page-header-title.header-left-content">
            <ShieldIcon className={styles::headerIcon} size={rem_from_px(20.0)} weight={Weight::Fill}
                data-flx="channel.channel-page-header-title.header-icon" />
            <span className={styles::headerLabel} data-flx="channel.channel-page-header-title.header-label">{tr!("Roles")}</span>
        </div>
    };
    let nothing = jsx! {
        <StatusSlate icon={ShieldIcon::ICON} title={tr!("There's nothing to pick here")}
            description={tr!("This community doesn't have any roles you can pick.")} fullHeight />
    };
    jsx! {
        <ChannelViewScaffold header={CHANNEL_HEADER.call(ChannelHeader { left: title, hide_pins: true, ..Default::default() })} chatArea={nothing} />
    }
}
