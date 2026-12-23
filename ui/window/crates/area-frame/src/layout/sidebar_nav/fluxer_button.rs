// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/FluxerButton.tsx

use super::fluxer_button_badge_utils::{get_fluxer_button_badge_count, FluxerButtonBadgeCount};
use super::fluxer_button_context_menu::FluxerButtonContextMenu;
use super::guild_list_indicator::resolve_guild_list_indicator_bar_target;
use crate::awaiting::rail_items::{
    direct_messages_disabled, dm_channels, friends_disabled, has_unread,
    incoming_friend_request_count, inline_dms_collapsed, open_context_menu_from_event, personal_notes_enabled,
    selected_channel_id, show_collapsed_unread_dms_badge, show_incoming_friend_request_badge, use_hover,
    MentionBadgeAnimated,
};
use crate::hooks::use_context_menu_hover_state::use_context_menu_hover_state;
use base::{tr, Id};
use css::GuildsLayout as styles;
use icons::ChatCircleIcon;
use router::use_location;
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::motion::{self, AnimatePresence, Ease, Transition};
use ui_base::tooltip::{Tooltip, TooltipPosition, TooltipSize};
use view::prelude::*;
use view::LazyText;

/// `Routes.isHomeRoute`, without the pages Relay has not.
fn is_home_route(pathname: &str) -> bool {
    pathname.starts_with("/channels/@me") || matches!(pathname, "/bookmarks" | "/mentions" | "/notifications" | "/you")
}

#[component]
pub fn FluxerButton() -> Node {
    let (hover_ref, is_hovering) = use_hover();
    let button_ref = use_ref(|| None::<web::HtmlButtonElement>);
    let icon_ref = use_ref(|| None::<HtmlElement>);
    let context_menu_open = use_context_menu_hover_state(button_ref, true);
    let is_selected = is_home_route(&use_location().pathname());
    let selected_channel = selected_channel_id(Id::ME);
    let inline_dms_collapsed = inline_dms_collapsed();
    let show_collapsed_unread_dms_badge = show_collapsed_unread_dms_badge();
    let show_incoming_friend_request_badge = show_incoming_friend_request_badge();
    let incoming_friend_request_count = incoming_friend_request_count();
    let unread_dm_count = use_computed((inline_dms_collapsed, show_collapsed_unread_dms_badge), move || {
        if !inline_dms_collapsed || !show_collapsed_unread_dms_badge {
            return 0;
        }
        dm_channels().iter().filter(|channel| has_unread(channel.id)).count() as u32
    });
    let badge_count = get_fluxer_button_badge_count(FluxerButtonBadgeCount {
        incoming_friend_request_count,
        inline_dms_collapsed,
        show_collapsed_unread_dms_badge,
        show_incoming_friend_request_badge,
        unread_dm_count,
    });
    let dms_disabled = direct_messages_disabled();
    let home = if dms_disabled && !friends_disabled() {
        tr!("Friends")
    } else if dms_disabled && personal_notes_enabled() {
        tr!("Personal notes")
    } else if dms_disabled {
        tr!("Home")
    } else {
        tr!("Direct messages")
    };
    let mut parts = vec![home.to_string()];
    if unread_dm_count > 0 {
        parts.push(tr!("{count, plural, one {# unread DM} other {# unread DMs}}", count = unread_dm_count).to_string());
    }
    if show_incoming_friend_request_badge && incoming_friend_request_count > 0 {
        let requests = tr!("{count, plural, one {# friend request} other {# friend requests}}", count = incoming_friend_request_count);
        parts.push(requests.to_string());
    }
    let direct_messages_label = parts.join(", ");
    let handle_select = move || match selected_channel.filter(|_| !dms_disabled) {
        Some(channel) => router::transition_to(&format!("/channels/@me/{channel}")),
        None => router::transition_to("/channels/@me"),
    };
    let should_show_hover_state = is_hovering || context_menu_open;
    let indicator_target = resolve_guild_list_indicator_bar_target(is_selected, should_show_hover_state);
    let is_active = should_show_hover_state || is_selected;
    jsx! {
        <Tooltip position={TooltipPosition::Right} size={TooltipSize::Large} text={LazyText::Text(home)}>
            <FocusRing offset={Offset::all(-2.0)} focusTarget={button_ref} ringTarget={icon_ref} data-flx="app.sidebar-nav.fluxer-button.focus-ring">
                <button
                    type="button"
                    className={cx![styles::fluxerButton, (context_menu_open, styles::contextMenuHover)]}
                    aria-label={direct_messages_label}
                    aria-current={is_selected.then_some("page")}
                    data-guild-list-focus-item="true"
                    onClick={handle_select}
                    onContextMenu={|e: MouseEvent| open_context_menu_from_event(&e, |on_close| jsx! { <FluxerButtonContextMenu on_close={on_close} /> })}
                    ref={hover_ref}
                    ref={button_ref}
                    data-flx="app.sidebar-nav.fluxer-button.fluxer-button.select"
                >
                    <AnimatePresence>
                        {is_active.then(|| jsx! {
                            <div className={styles::guildIndicator} data-flx="app.sidebar-nav.fluxer-button.guild-indicator">
                                <motion::Span
                                    className={styles::guildIndicatorBar}
                                    initial={false}
                                    animate={indicator_target}
                                    exit={ui_base::target! { "opacity" => 0, "height" => 0 }}
                                    transition={Transition::tween(0.2).ease([0.25, 0.1, 0.25, 1.0])}
                                    data-flx="app.sidebar-nav.fluxer-button.guild-indicator-bar"
                                />
                            </div>
                        })}
                    </AnimatePresence>
                    <div className={styles::relative} data-flx="app.sidebar-nav.fluxer-button.relative">
                        <motion::Div
                            ref={icon_ref}
                            className={cx![styles::fluxerButtonIcon, (is_selected, styles::fluxerButtonIconSelected)]}
                            animate={ui_base::target! { "border-radius" => if is_active { "30%" } else { "50%" } }}
                            initial={false}
                            transition={Transition::tween(0.07).ease(Ease::EaseOut)}
                            data-flx="app.sidebar-nav.fluxer-button.fluxer-button-icon"
                        >
                            <ChatCircleIcon weight="fill" className={styles::messageBubbleIcon} data-flx="app.sidebar-nav.fluxer-button.message-bubble-icon" />
                        </motion::Div>
                        <div className={cx![styles::guildBadge, (badge_count > 0, styles::guildBadgeActive)]} data-flx="app.sidebar-nav.fluxer-button.guild-badge">
                            <MentionBadgeAnimated mentionCount={badge_count} size="small" />
                        </div>
                    </div>
                </button>
            </FocusRing>
        </Tooltip>
    }
}
