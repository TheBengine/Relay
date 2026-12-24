// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/GuildLayout.tsx: the lines above a community

use base::constants::guild_constants::guild_features;
use base::{tr, Id, Permissions};
use css::GuildLayout as styles;
use host::log::Logger;
use state::guild::guild_commands;
use state::permissions::permission::On;
use state::slots::{self, Confirm};
use state::{guilds, permission, runtime_config, selected_channel};
use ui::nagbar::{Nagbar, NagbarButton, NagbarTone};
use std::rc::Rc;
use view::prelude::*;

const LOG: Logger = Logger::new("GuildLayout");

/// `NagbarState`, the part about communities. Dismissed until the window is loaded again.
#[derive(Default)]
pub struct DismissedNagbars {
    invites_disabled: rx::ObsSet<Id>,
    mfa_requirement: rx::ObsSet<Id>,
}
rx::store!(pub fn dismissed_nagbars() -> DismissedNagbars = DismissedNagbars::default(););
impl DismissedNagbars {
    pub fn invites_disabled(&self, guild: Id) -> bool {
        self.invites_disabled.contains(&guild)
    }
    pub fn mfa_requirement(&self, guild: Id) -> bool {
        self.mfa_requirement.contains(&guild)
    }
}

fn on_white(background_color: &'static str) -> NagbarTone {
    NagbarTone { background_color, text_color: "white" }
}

#[component]
pub fn InvitesDisabledNagbar(guild_id: Id) -> Node {
    let Some(guild) = guilds().get_guild(guild_id) else { return Node::Empty };
    let manages = permission().can(Permissions::MANAGE_GUILD, On::either(None, Some(guild_id)));
    let can_manage_guild = selected_channel().current_channel_id().is_some() && manages;
    let text = if guild.has_feature(guild_features::RAID_DETECTED) {
        tr!(
            "Invites to {communityName} are currently disabled because {productName} detected a potential raid. New people cannot join right now.",
            communityName = guild.name.clone(),
            productName = runtime_config().product_name()
        )
    } else {
        tr!("Invites to {communityName} are currently disabled", communityName = guild.name.clone())
    };
    let enable = move || {
        slots::CONFIRM.call(Confirm {
            title: tr!("Enable invites for this community"),
            description: tr!("Are you sure you want to enable invites? This will allow users to join this community through invite links again."),
            primary_text: tr!("Enable"),
            primary_variant: "primary",
            on_primary: Rc::new(move || view::spawn(async move {
                if let Err(error) = guild_commands::toggle_feature(guild_id, guild_features::INVITES_DISABLED, false).await {
                    LOG.error(format!("invitations stay off: {error}"));
                }
            })),
        });
    };
    jsx! {
        <Nagbar tone={on_white("rgb(234 88 12)")} onDismiss={move || { dismissed_nagbars().invites_disabled.insert(guild_id); }}>
            <div className={styles::nagbarContent} data-flx="app.guild-layout.invites-disabled-nagbar.nagbar-content">
                <p className={styles::nagbarText} data-flx="app.guild-layout.invites-disabled-nagbar.nagbar-text">{text}</p>
                <div className={styles::nagbarActionsDesktop} data-flx="app.guild-layout.invites-disabled-nagbar.nagbar-actions">
                    {can_manage_guild.then(|| jsx! { <NagbarButton onClick={enable}>{tr!("Enable invites again")}</NagbarButton> })}
                </div>
            </div>
        </Nagbar>
    }
}

#[component]
pub fn GuildMfaRequirementNagbar(guild_id: Id) -> Node {
    let Some(guild) = guilds().get_guild(guild_id) else { return Node::Empty };
    jsx! {
        <Nagbar tone={on_white("rgb(180 83 9)")} onDismiss={move || { dismissed_nagbars().mfa_requirement.insert(guild_id); }}>
            <div className={styles::nagbarContent} role="status" aria-live="polite"
                data-flx="app.guild-layout.guild-mfa-requirement-nagbar.nagbar-content">
                <p className={styles::nagbarText} data-flx="app.guild-layout.guild-mfa-requirement-nagbar.nagbar-text">
                    {tr!(
                        "Moderation actions in {communityName} require two-factor authentication. Enable 2FA to kick, ban, time out, or delete messages here.",
                        communityName = guild.name.clone()
                    )}
                </p>
                <div className={styles::nagbarActionsDesktop} data-flx="app.guild-layout.guild-mfa-requirement-nagbar.nagbar-actions">
                    <NagbarButton onClick={|| slots::OPEN_USER_SETTINGS.call(Some("account_security"))}>
                        {tr!("Enable two-factor authentication")}
                    </NagbarButton>
                </div>
            </div>
        </Nagbar>
    }
}
