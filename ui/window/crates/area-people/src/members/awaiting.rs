// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stands in for what other crates do not have yet, each with the file of the source it comes from. The same
//! elements; each goes as soon as the real one is there.

use base::wire::VoiceState;
use base::Id;
use icons::{Icon, IconRef};
use indexmap::IndexMap;
use state::slots::{self, UserPopout};
use state::voice_states;
use std::rc::Rc;
use ui::action_menu::MenuGroup;
use ui::commands::context_menu_commands;
use ui_base::theme::rem_from_px;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

/// area-frame: features/app/components/layout/OutlineFrame.tsx, with what the member list uses of it: no upper border.
#[component]
pub fn OutlineFrame(#[default(true)] left: bool, children: Node) -> Node {
    use css::OutlineFrame as styles;
    let style = style! {
        "--outline-frame-clip-radius" => (!left).then_some("var(--outline-radius, 0px)"),
        "--outline-frame-start-border-width" => (!left).then_some("0px"),
        "border-left" => (!left).then_some("none"),
    };
    jsx! {
        <div className={styles::bounds} data-flx="app.outline-frame.bounds">
            <div className={cx![styles::frame, styles::frameHideTop]} style={style} data-flx="app.outline-frame.frame">
                <div className={styles::clip} data-flx="app.outline-frame.clip">
                    <div className={styles::contentWrapper} data-flx="app.outline-frame.content-wrapper">
                        <div className={styles::body} data-flx="app.outline-frame.body">{children}</div>
                    </div>
                </div>
            </div>
        </div>
    }
}

/// area-messages: features/channel/components/ChannelPageHeaderTitle.tsx
#[component]
pub fn ChannelPageHeaderTitle(icon: IconRef, label: Str) -> Node {
    use css::ChannelPageHeaderTitle as styles;
    jsx! {
        <div className={styles::headerLeftContent} data-flx="channel.channel-page-header-title.header-left-content">
            <Icon icon={icon} className={styles::headerIcon} size={rem_from_px(20)} weight="fill"
                data-flx="channel.channel-page-header-title.header-icon" />
            <span className={styles::headerLabel} data-flx="channel.channel-page-header-title.header-label">{label}</span>
        </div>
    }
}

/// Oneself too, once the server has told of it. Followed while drawing.
pub fn is_member_list_typing(channel: Id, user: Id) -> bool {
    state::rolling_typing().is_member_list_typing(channel, user, state::users().current_user_id())
}

/// `VoiceRuntime.getAllVoiceStates()`: communities (`Id::ME` for calls), their channels, who is there.
pub type AllVoiceStates = IndexMap<Id, IndexMap<Id, Vec<Rc<VoiceState>>>>;
pub fn all_voice_states() -> AllVoiceStates {
    let mut all = AllVoiceStates::default();
    for state in voice_states().get_connection_voice_states() {
        if let Some(channel) = state.channel_id.value() {
            let guild = state.guild_id.value().copied().unwrap_or(Id::ME);
            all.entry(guild).or_default().entry(*channel).or_default().push(state.clone());
        }
    }
    all
}

/// area-profiles: features/channel/components/PreloadableUserPopout.tsx, as the slot asks for it; else what it is around.
pub fn member_popout(popout: slots::MemberPopout) -> Node {
    if slots::MEMBER_POPOUT.is_filled() {
        slots::MEMBER_POPOUT.call(popout)
    } else if slots::USER_POPOUT.is_filled() {
        let slots::MemberPopout { user, guild, child, .. } = popout;
        slots::USER_POPOUT.call(UserPopout { user: user.id, guild, position: "right-start", channel: None, tooltip: None, disable_context_menu: false, child })
    } else {
        popout.child
    }
}

/// features/window/hooks/useFluxerDocumentTitle.ts, by its slot
pub fn use_document_title(parts: Vec<Str>) {
    slots::USE_DOCUMENT_TITLE.call(parts);
}

/// features/ui/action_menu/items/CopyMenuItems.tsx: ids of Relay are made up on this PC, so none are offered.
#[component]
fn CopyRoleIdMenuItem() -> Node {
    Node::Empty
}
/// features/ui/action_menu/RoleContextMenu.tsx, without the actions that only the roles page gives it
fn role_context_menu() -> Node {
    jsx! { <MenuGroup><CopyRoleIdMenuItem /></MenuGroup> }
}
pub fn open_role_context_menu(event: &MouseEvent) {
    context_menu_commands::open_from_event(event, role_context_menu, Default::default());
}
pub fn open_role_context_menu_for_element(element: &HtmlElement) {
    context_menu_commands::open_for_element(element, role_context_menu, None, Default::default());
}

/// `text` as a tooltip only where it does not fit.
pub fn with_tooltip(text: Option<Str>, content: Node) -> Node {
    match text {
        Some(text) => jsx! { <Tooltip text={text}>{content}</Tooltip> },
        None => content,
    }
}
