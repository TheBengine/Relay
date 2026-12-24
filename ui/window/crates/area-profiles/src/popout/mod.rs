// SPDX-License-Identifier: AGPL-3.0-or-later

//! The small profile that opens on a name or a picture.

mod preloadable_user_popout;
mod user_profile_popout;

pub use user_profile_popout::use_member_presence;
use preloadable_user_popout::PreloadableUserPopout;
use state::slots::{self, AuthorPopout, MemberPopout, UserPopout};
use state::users;
use ui_base::floating::Placement;
use ui_base::popover::PopoutAnimation;
use view::prelude::*;

pub fn register() {
    slots::USER_POPOUT.fill(|shown| {
        let UserPopout { user, guild, channel, position, tooltip, disable_context_menu, child } = shown;
        let Some(user) = users().get_user(user) else { return child };
        let position = Placement::parse(position).unwrap_or(Placement::RIGHT_START);
        jsx! {
            <PreloadableUserPopout user={user} guildId={guild} channelId={channel} position={position} tooltip={tooltip}
                disableContextMenu={disable_context_menu}>
                {child}
            </PreloadableUserPopout>
        }
    });
    slots::USER_POPOUT_FOLLOWED.fill(|(shown, on_change)| {
        let UserPopout { user, guild, channel, position, tooltip, disable_context_menu, child } = shown;
        let Some(user) = users().get_user(user) else { return child };
        let position = Placement::parse(position).unwrap_or(Placement::RIGHT_START);
        let told = |open: bool| {
            let on_change = on_change.clone();
            Some(Callback::new(move |()| on_change.call(open)))
        };
        jsx! {
            <PreloadableUserPopout user={user} guildId={guild} channelId={channel} position={position} tooltip={tooltip}
                disableContextMenu={disable_context_menu} onPopoutOpen={told(true)} onPopoutClose={told(false)}>
                {child}
            </PreloadableUserPopout>
        }
    });
    // The member list has its own menu on a row.
    slots::MEMBER_POPOUT.fill(|MemberPopout { user, guild, member, channel, child }| jsx! {
        <PreloadableUserPopout user={user} guildId={guild} guildMember={member} channelId={channel} position={Placement::LEFT_START}
            disableContextMenu disableBackdrop profilePopoutAnimationType={PopoutAnimation::ProfileSlideInverted}>
            {child}
        </PreloadableUserPopout>
    });
    slots::AUTHOR_POPOUT.fill(|AuthorPopout { user, webhook, guild, channel, message, on_toggle, child }| {
        let told = |open: bool| on_toggle.clone().map(|on_toggle| Callback::new(move |()| on_toggle.call(open)));
        jsx! {
            <PreloadableUserPopout user={user} isWebhook={webhook.is_some()} guildId={guild} channelId={channel} message={message}
                onPopoutOpen={told(true)} onPopoutClose={told(false)}>
                {child}
            </PreloadableUserPopout>
        }
    });
}
