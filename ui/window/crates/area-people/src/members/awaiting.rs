// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stands in for what other crates do not have yet, each with the file of the source it comes from. The same
//! elements; each goes as soon as the real one is there.

use base::wire::VoiceState;
use base::{tr, Id};
use icons::{CaretDownIcon, Icon, IconRef};
use state::app::runtime_config::runtime_config;
use state::messaging::media_proxy_utils::set_path_query_params;
use state::slots::{self, UserPopout};
use state::user::avatar_utils::{get_emoji_url, get_role_icon_url};
use state::GuildRole;
use std::rc::Rc;
use ui::action_menu::{MenuGroup, MenuItemRadio};
use ui::commands::context_menu_commands;
use ui_base::focus_ring::FocusRing;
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

/// area-messages: features/channel/components/channel_view/ChannelViewScaffold.tsx, without a panel beside it
#[component]
pub fn ChannelViewScaffold(header: Node, chat_area: Node) -> Node {
    use css::ChannelIndexPage as styles;
    jsx! {
        <div className={styles::channelGrid} data-flx="channel.channel-view.channel-view-scaffold.channel-grid">
            <div data-flx="channel.channel-view.channel-view-scaffold.div">{header}</div>
            <div className={styles::contentGrid} data-flx="channel.channel-view.channel-view-scaffold.content-grid">
                <div className={styles::chatAreaSlot} data-flx="channel.channel-view.channel-view-scaffold.chat-area-slot">
                    {chat_area}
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

/// area-messages: features/typing/rolling/RollingTypingStore.ts, isMemberListTyping
pub fn is_member_list_typing(_channel: Id, _user: Id) -> bool {
    false
}

/// area-calls: VoiceRuntime.getAllVoiceStates(): communities (`Id::ME` for calls), their channels, the connections there
pub type AllVoiceStates = Vec<(Id, Vec<(Id, Vec<(Str, Rc<VoiceState>)>)>)>;
pub fn all_voice_states() -> AllVoiceStates {
    Vec::new()
}

/// area-profiles: features/channel/components/PreloadableUserPopout.tsx, as the slot asks for it; else what it is around.
pub fn member_popout(popout: slots::MemberPopout) -> Node {
    if slots::MEMBER_POPOUT.is_filled() {
        slots::MEMBER_POPOUT.call(popout)
    } else if slots::USER_POPOUT.is_filled() {
        let slots::MemberPopout { user, guild, child, .. } = popout;
        slots::USER_POPOUT.call(UserPopout { user: user.id, guild, position: "right-start", child })
    } else {
        popout.child
    }
}

/// features/window/hooks/useFluxerDocumentTitle.ts, by its slot
pub fn use_document_title(parts: Vec<Str>) {
    use_effect(parts.clone(), move || {
        let undo = if slots::DOCUMENT_TITLE.is_filled() { slots::DOCUMENT_TITLE.call(parts) } else { None };
        undo.map(|undo| move || undo.run())
    });
}

/// features/expressions/utils/EmojiUtils.ts, getEmojiURL
pub fn unicode_emoji_url(emoji: &str) -> Option<Str> {
    let points = base::unicode_emojis::to_code_points(emoji);
    let config = runtime_config().get_snapshot_or_null()?;
    let origin = config.static_cdn_endpoint.trim_end_matches('/');
    (!points.is_empty()).then(|| format!("{origin}/emoji/{points}.svg?v=2").into())
}

/// features/expressions/utils/CustomEmojiImageUrl.ts, buildCustomEmojiURL({id, animated: false})
pub fn build_custom_emoji_url(id: Id) -> Str {
    set_path_query_params(&get_emoji_url(id, false, None), &[("size", Some("128".into()))])
}

/// area-community: features/guild/components/RoleIcon.tsx, `decorative` and of size 16
#[component]
pub fn RoleIcon(role: Rc<GuildRole>, class_name: Option<Str>) -> Node {
    use css::RoleIcon as styles;
    let failed_src = use_state(|| None::<Str>);
    let is_picture = role.icon.as_ref().is_some_and(|icon| !icon.is_empty());
    let src = if is_picture {
        Some(get_role_icon_url(role.id, role.icon.as_deref(), 16.0)).filter(|url| !url.is_empty())
    } else {
        let emoji = role.unicode_emoji.as_deref().filter(|emoji| !emoji.is_empty());
        emoji.and_then(|emoji| {
            unicode_emoji_url(&base::unicode_emojis::unicode_emojis().normalize_name_to_surrogate(emoji))
        })
    };
    let Some(src) = src.filter(|src| failed_src.get().as_ref() != Some(src)) else { return Node::Empty };
    let image = rem_from_px(if is_picture { 16 } else { 14 });
    jsx! {
        <span className={cx![styles::roleIcon, class_name]} style={style! { "width" => rem_from_px(16), "height" => rem_from_px(16) }}
            aria-hidden={true} data-flx="guild.role-icon.role-icon">
            <img src={&src} alt="" style={style! { "width" => &image, "height" => &image }} draggable={false} loading="lazy"
                className={styles::roleIconImage} onError={move || failed_src.set(Some(src.clone()))}
                data-flx="guild.role-icon.role-icon-image" />
        </span>
    }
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

/// ui: features/ui/components/form/FormCombobox.tsx, for a choice among numbers. It looks the same while it is
/// closed; its list is a menu and nothing can be typed.
#[component]
pub fn Combobox(value: u32, options: &'static [u32], on_change: Callback<u32>, #[rest] rest: Attrs) -> Node {
    use css::FormCombobox as styles;
    let id = use_id();
    let group = use_ref(|| None::<HtmlElement>);
    let open = move || {
        let Some(group) = group.get() else { return };
        let rect = group.get_bounding_client_rect();
        let menu = with!((on_change) move || {
            let items = options.iter().map(|option| jsx! {
                <MenuItemRadio key={*option} selected={*option == value} closeOnSelect={true}
                    onSelect={with!((on_change) move || on_change.call(*option))}>
                    {option.to_string()}
                </MenuItemRadio>
            });
            jsx! { <MenuGroup>{items.collect::<Vec<_>>()}</MenuGroup> }
        });
        context_menu_commands::open_for_element(&group, menu, Some((rect.left(), rect.bottom() + 4.0)), Default::default());
    };
    let hidden = style! {
        "clip-path" => "inset(50%)", "overflow" => "hidden", "white-space" => "nowrap", "border" => "0px", "padding" => "0px",
        "width" => "1px", "height" => "1px", "margin" => "0px", "position" => "fixed", "top" => "0px", "left" => "0px",
    };
    jsx! {
        <div className={styles::container} {..rest}>
            <div data-flx="ui.form.combobox.control-wrap">
                <FocusRing within={true}>
                    <div ref={group} role="group" onClick={open} data-flx="ui.form.combobox.input-group"
                        className={cx![styles::inputGroup, styles::inputGroupDefault]}>
                        <input autoComplete="off" spellCheck="false" autoCorrect="off" autoCapitalize="none" role="combobox"
                            aria-expanded="false" aria-haspopup="listbox" aria-autocomplete="list" id={&id} placeholder="Select…"
                            data-1p-ignore="true" data-op-ignore="true" data-lpignore="true" data-bwignore="true"
                            data-form-type="other" data-protonpass-ignore="true" data-flx="ui.form.combobox.input"
                            className={cx![styles::input, styles::inputDefault]} value={value.to_string()} readOnly={true} />
                        <div className={styles::actionButtons} data-flx="ui.form.combobox.action-buttons">
                            <button type="button" tabIndex={-1} aria-expanded="false" aria-haspopup="listbox" aria-label={tr!("Open popup")}
                                data-flx="ui.form.combobox.trigger-button" className={styles::triggerButton}>
                                <CaretDownIcon weight="bold" className={styles::triggerIcon} data-flx="ui.form.combobox.trigger-icon" />
                            </button>
                        </div>
                    </div>
                </FocusRing>
                <input id={format!("{id}-hidden-input")} autoComplete="list" tabIndex={-1} aria-hidden="true" readOnly={true}
                    value={value.to_string()} style={hidden} />
            </div>
        </div>
    }
}

/// `text` as a tooltip only where it does not fit.
pub fn with_tooltip(text: Option<Str>, content: Node) -> Node {
    match text {
        Some(text) => jsx! { <Tooltip text={text}>{content}</Tooltip> },
        None => content,
    }
}
