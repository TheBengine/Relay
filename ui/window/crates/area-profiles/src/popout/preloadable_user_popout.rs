// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/PreloadableUserPopout.tsx, without phones

use super::user_profile_popout::UserProfilePopout;
use crate::card::surface_state::use_user_profile_hover_preload;
use crate::menus::{GuildMemberContextMenu, UserContextMenu};
use base::Id;
use state::component_bus::INSERT_MENTION;
use state::{guild_members, GuildMember, Message, User};
use std::rc::Rc;
use ui::commands::context_menu_commands;
use ui_base::floating::Placement;
use view::LazyText;
use ui_base::popover::{Popout, PopoutAnimation, PopoutRender};
use view::prelude::*;
use view::EventArg;

/// Shift on a name writes it into the message instead.
fn is_shift_mention_click(event: &MouseEvent) -> bool {
    event.shift_key() && !event.meta_key() && !event.ctrl_key() && !event.alt_key() && event.button() == 0
}

#[component]
pub fn PreloadableUserPopout(
    user: Rc<User>,
    is_webhook: bool,
    guild_id: Option<Id>,
    guild_member: Option<Rc<GuildMember>>,
    channel_id: Option<Id>,
    message: Option<Rc<Message>>,
    #[default(Placement::RIGHT_START)] position: Placement,
    tooltip: Option<Str>,
    disable_context_menu: bool,
    disable_backdrop: bool,
    on_popout_open: Option<Callback>,
    on_popout_close: Option<Callback>,
    #[default(PopoutAnimation::ProfileSlide)] profile_popout_animation_type: PopoutAnimation,
    children: Node,
) -> Node {
    let user_id = user.id;
    let member = guild_member.or_else(|| guild_members().get_member(guild_id?, user_id));
    let preload = use_user_profile_hover_preload(user_id, guild_id, !is_webhook);
    let child = children.only();
    let own = child.attrs();
    let context_menu = with!((user, member) move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        // A webhook's menu has nothing but its id.
        if is_webhook {
            return;
        }
        let menu = with!((user, member, message) move |on_close: Callback| match guild_id {
            Some(guild_id) => jsx! {
                <GuildMemberContextMenu user={&user} guildId={guild_id} channelId={channel_id} member={&member} message={&message}
                    onClose={on_close} />
            },
            None => jsx! { <UserContextMenu user={&user} channelId={channel_id} message={&message} onClose={on_close} /> },
        });
        context_menu_commands::open_from_event(&event, menu, Default::default());
    });
    let own_click = own.handler("click");
    let click = move |fired: view::Fired| {
        let event = MouseEvent::from_fired(&fired);
        if !is_webhook && is_shift_mention_click(&event) {
            event.prevent_default();
            event.stop_propagation();
            INSERT_MENTION.dispatch(user_id);
        } else if let Some(own_click) = &own_click {
            own_click.call(&fired);
        }
    };
    let (enter, leave) = (preload.schedule, preload.cancel);
    let mut more = Attrs::new()
        .on("click", click)
        .on("mouseenter", move || enter.run())
        .on("mouseleave", move || leave.run());
    for name in ["mouseenter", "mouseleave"] {
        if let Some(handler) = own.handler(name) {
            more = more.also_on(name, handler);
        }
    }
    if !disable_context_menu {
        more = more.on("contextmenu", context_menu);
    }
    let render = move |PopoutRender { on_close, .. }: PopoutRender| jsx! {
        <UserProfilePopout key={format!("{user_id}:{}:{is_webhook}", guild_id.map_or("global".to_owned(), |guild| guild.to_string()))}
            user={&user} isWebhook={is_webhook} guildId={guild_id} guildMember={&member} onClose={on_close} />
    };
    jsx! {
        <Popout render={render} position={position} tooltip={tooltip.map(LazyText::Text)} animationType={profile_popout_animation_type} constrainHeight={false} freezePosition
            keepOpenOnTargetUnmount disableBackdrop={disable_backdrop} onOpen={on_popout_open} onClose={on_popout_close}
            shouldOpenOnClick={move |event: MouseEvent| is_webhook || !is_shift_mention_click(&event)}>
            {child.with_attrs(more)}
        </Popout>
    }
}
