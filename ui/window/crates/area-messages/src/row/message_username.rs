// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageUsername.tsx

use super::author_popout::author_popout;
use super::message_view_context::MESSAGE_VIEW_CONTEXT;
use base::Id;
use css::Message as styles;
use shared::use_context_menu_hover_state::use_context_menu_hover_state;
use state::slots::AuthorPopout;
use state::user::nickname_utils::get_nickname;
use state::{GuildMember, Message, User};
use std::rc::Rc;
use ui::utils::keyboard_utils::is_keyboard_activation_key;
use ui::FocusRing;
use ui_base::state::keyboard_mode;
use view::prelude::*;

#[component]
pub fn MessageUsername(
    user: Rc<User>,
    message: Rc<Message>,
    guild_id: Option<Id>,
    member: Option<Rc<GuildMember>>,
    class_name: Str,
    preview_color: Option<Str>,
    preview_name: Option<Str>,
) -> Node {
    let element = use_ref(|| None::<HtmlElement>);
    let context_menu_open = use_context_menu_hover_state(element, true);
    let display_name = preview_name
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| get_nickname(&user, guild_id, Some(message.channel_id)));
    let color = preview_color
        .filter(|color| !color.is_empty())
        .or_else(|| member.as_ref().and_then(|member| member.color_string()));
    let on_toggle = use_context(&MESSAGE_VIEW_CONTEXT).and_then(|shown| shown.on_popout_toggle);
    let handle_key_down = move |event: KeyboardEvent| {
        if event.default_prevented() || !is_keyboard_activation_key(&event.key()) {
            return;
        }
        event.prevent_default();
        if let Some(element) = element.get() {
            element.click();
        }
    };
    let child = jsx! {
        <FocusRing>
            <span className={cx![class_name, context_menu_open.then_some(styles::contextMenuUnderline)]}
                style={style! { "color" => color }} data-user-id={user.id.to_string()}
                data-guild-id={guild_id.map(|id| id.to_string())} tabIndex={keyboard_mode().enabled().then_some(0)} role="button"
                ref={element} onKeyDown={handle_key_down} data-flx="channel.message-username.context-menu-underline.key-down">
                {display_name}
            </span>
        </FocusRing>
    };
    if message.is_crosspost_copy() {
        return child;
    }
    author_popout(AuthorPopout {
        user,
        webhook: message.webhook_id,
        guild: guild_id,
        channel: Some(message.channel_id),
        message: Some(message),
        on_toggle,
        child,
    })
}
