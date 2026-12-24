// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/GuildListDMItem.tsx

use super::guild_list_indicator::resolve_guild_list_indicator_bar_target;
use super::use_guild_list_item_state::mention_count_aria;
use super::voice_badge::{VoiceBadge, VoiceBadgeActivity};
use crate::awaiting::rail_items::{
    channel_unread_state, dm_display_name, group_dm_avatar_without_status, has_active_call, has_unread, is_dm_directly_muted,
    mention_count, nickname, open_context_menu_from_event, select_channel, use_hover, voice_channel_icon,
    voice_states_in_dm, AvatarStack, ChannelUnreadState, LongPressable, MentionBadgeAnimated, StatusAwareAvatar,
};
use crate::hooks::use_context_menu_hover_state::use_context_menu_hover_state;
use crate::hooks::use_sidebar_voice_summary::{
    use_sidebar_voice_summary, SidebarVoiceRow, SidebarVoiceRowKey, SidebarVoiceSummaryInput,
};
use base::{tr, Id};
use css::{GuildListDMItem as styles, GuildsLayout as guild_styles};
use icons::MonitorPlayIcon;
use state::slots::{self, MenuFor};
use state::{users, Channel, User};
use std::rc::Rc;
use ui_base::accessibility::accessibility;
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::motion::{self, AnimatePresence, Ease, Transition};
use ui_base::state::keyboard_mode;
use ui_base::tooltip::{Tooltip, TooltipPosition, TooltipSize};
use view::prelude::*;
use view::LazyText;

pub fn resolve_dm_list_item_unread_state(channel: Id) -> ChannelUnreadState {
    let shows_faded = accessibility().show_faded_unread_on_muted_channels();
    channel_unread_state(has_unread(channel), mention_count(channel), is_dm_directly_muted(channel), shows_faded)
}

/// What hovering says while somebody is in a call there.
fn call_tooltip(display_name: &Str, voice_rows: &[SidebarVoiceRow], channel: Id) -> Node {
    let rows = voice_rows.iter().map(|row| {
        let icon = match row.key {
            SidebarVoiceRowKey::Screenshare => jsx! {
                <MonitorPlayIcon weight="bold" className={guild_styles::guildVoiceIcon}
                    data-flx="app.sidebar-nav.guild-list-dm-item.tooltip-content.monitor-play-icon" />
            },
            SidebarVoiceRowKey::Voice => {
                voice_channel_icon(guild_styles::guildVoiceIcon, "app.sidebar-nav.guild-list-dm-item.tooltip-content.speaker-high-icon")
            }
        };
        jsx! {
            <div key={row.key.as_str()} className={guild_styles::guildVoiceInfo} data-flx="app.sidebar-nav.guild-list-dm-item.tooltip-content.div--3">
                {icon}
                <AvatarStack size={28} maxVisible={3} users={row.users.clone()} channelId={channel}
                    data-flx="app.sidebar-nav.guild-list-dm-item.tooltip-content.avatar-stack" />
            </div>
        }
    });
    jsx! {
        <div className={guild_styles::guildTooltipContainer} data-flx="app.sidebar-nav.guild-list-dm-item.tooltip-content.div">
            <div className={guild_styles::guildTooltipHeader} data-flx="app.sidebar-nav.guild-list-dm-item.tooltip-content.div--2">
                <span className={guild_styles::guildTooltipName} data-flx="app.sidebar-nav.guild-list-dm-item.tooltip-content.span">
                    {display_name}
                </span>
            </div>
            {rows.collect::<Vec<_>>()}
        </div>
    }
}

#[component]
fn ResolvedDMListItem(
    channel: Rc<Channel>,
    is_selected: bool,
    class_name: Option<Str>,
    voice_call_active: bool,
    on_hover_start: Callback<Id>,
    on_hover_end: Callback<Id>,
    is_group_dm: bool,
    recipient: Option<Rc<User>>,
) -> Node {
    let id = channel.id;
    let (hover_ref, is_hovering) = use_hover();
    let button_ref = use_ref(|| None::<web::HtmlButtonElement>);
    let icon_ref = use_ref(|| None::<HtmlElement>);
    let context_menu_open = use_context_menu_hover_state(button_ref, true);
    let is_focused = use_state(|| false);
    let keyboard_mode_enabled = keyboard_mode().enabled();
    let is_muted = is_dm_directly_muted(id);
    let mention_count = mention_count(id);
    let unread_state = resolve_dm_list_item_unread_state(id);
    let display_name = match &recipient {
        Some(recipient) if !is_group_dm => nickname(recipient, None, Some(id)),
        _ => dm_display_name(&channel),
    };
    let has_active_call = has_active_call(id);
    let is_in_call = has_active_call || voice_call_active;
    let voice_states = if is_in_call { voice_states_in_dm(id) } else { Default::default() };
    let voice = use_sidebar_voice_summary(&SidebarVoiceSummaryInput::Channel { channel: id, voice_states });
    let voice_badge_activity = voice.badge_activity.or(voice_call_active.then_some(VoiceBadgeActivity::Voice));
    let mut parts = vec![display_name.to_string()];
    let mut say = |part: Str| parts.push(part.to_string());
    if is_selected {
        say(tr!("selected"));
    }
    if mention_count > 0 {
        say(mention_count_aria(mention_count));
    } else if unread_state.has_unread_messages {
        say(tr!("unread"));
    }
    if is_muted {
        say(tr!("muted"));
    }
    if is_in_call || voice.has_voice_activity {
        say(tr!("active call"));
    }
    let handle_context_menu = with!((channel, recipient) move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        let (channel, recipient) = (channel.clone(), recipient.clone());
        open_context_menu_from_event(&event, move |on_close| {
            if is_group_dm {
                slots::GROUP_DM_CONTEXT_MENU.call(MenuFor { about: channel.clone(), on_close })
            } else {
                slots::DM_CONTEXT_MENU.call(MenuFor { about: (channel.clone(), recipient.clone()), on_close })
            }
        });
    });
    let should_show_hover_state = is_hovering || context_menu_open;
    let indicator_target = resolve_guild_list_indicator_bar_target(is_selected, should_show_hover_state);
    let tooltip_content = if voice.has_voice_activity {
        LazyText::Make(Callback::new(move |()| call_tooltip(&display_name, &voice.voice_rows, id)))
    } else {
        LazyText::Text(display_name)
    };
    let show_controls = should_show_hover_state || (keyboard_mode_enabled && is_focused.get());
    let reduced = accessibility().use_reduced_motion();
    let indicator_exit =
        if reduced { indicator_target.clone() } else { ui_base::target! { "opacity" => 0, "height" => 0 } };
    let avatar = if is_group_dm {
        group_dm_avatar_without_status(&channel, 44)
    } else {
        jsx! {
            <>{recipient.map(|recipient| jsx! {
                <StatusAwareAvatar disablePresence={true} user={recipient} size={44} className={styles::fullSize} />
            })}</>
        }
    };
    jsx! {
        <Tooltip position={TooltipPosition::Right} size={TooltipSize::Large} text={tooltip_content}>
            <LongPressable
                className={cx![
                    guild_styles::dmListItem,
                    class_name,
                    (context_menu_open, guild_styles::contextMenuHover),
                    (is_muted, styles::muted),
                ]}
                onLongPress={|| ()}
                data-flx="app.sidebar-nav.guild-list-dm-item.dm-list-item.muted"
            >
                <FocusRing offset={Offset::all(-2.0)} focusTarget={button_ref} ringTarget={icon_ref} data-flx="app.sidebar-nav.guild-list-dm-item.dm-list-item.focus-ring">
                    <button
                        type="button"
                        className={styles::button}
                        aria-label={parts.join(", ")}
                        aria-current={is_selected.then_some("page")}
                        data-guild-list-focus-item="true"
                        onClick={move || select_channel(Id::ME, Some(id))}
                        onContextMenu={handle_context_menu}
                        onMouseEnter={move || on_hover_start.call(id)}
                        onMouseLeave={move || on_hover_end.call(id)}
                        onFocus={move || is_focused.set(true)}
                        onBlur={move || is_focused.set(false)}
                        ref={hover_ref}
                        ref={button_ref}
                        data-flx="app.sidebar-nav.guild-list-dm-item.dm-list-item.button.select"
                    >
                        <AnimatePresence>
                            {(unread_state.should_show_unread_indicator || is_selected || show_controls).then(|| jsx! {
                                <div className={guild_styles::guildIndicator} data-flx="app.sidebar-nav.guild-list-dm-item.dm-list-item.div">
                                    <motion::Span
                                        className={guild_styles::guildIndicatorBar}
                                        initial={false}
                                        animate={indicator_target}
                                        exit={indicator_exit}
                                        transition={Transition::tween(if reduced { 0.0 } else { 0.2 }).ease([0.25, 0.1, 0.25, 1.0])}
                                        data-flx="app.sidebar-nav.guild-list-dm-item.dm-list-item.span"
                                    />
                                </div>
                            })}
                        </AnimatePresence>
                        <div className={styles::relative} data-flx="app.sidebar-nav.guild-list-dm-item.dm-list-item.relative">
                            <motion::Div
                                ref={icon_ref}
                                className={guild_styles::dmIcon}
                                animate={ui_base::target! { "border-radius" => if is_selected || show_controls { "30%" } else { "50%" } }}
                                initial={false}
                                transition={Transition::tween(if reduced { 0.0 } else { 0.07 }).ease(Ease::EaseOut)}
                                data-flx="app.sidebar-nav.guild-list-dm-item.dm-list-item.div--2"
                            >
                                {avatar}
                            </motion::Div>
                            <div
                                className={cx![guild_styles::guildBadge, (mention_count > 0, guild_styles::guildBadgeActive)]}
                                data-flx="app.sidebar-nav.guild-list-dm-item.dm-list-item.div--3"
                            >
                                <MentionBadgeAnimated mentionCount={mention_count} size="small" />
                            </div>
                            {voice_badge_activity.map(|activity| jsx! { <VoiceBadge activity={activity} /> })}
                        </div>
                    </button>
                </FocusRing>
            </LongPressable>
        </Tooltip>
    }
}

/// `DMListItem` in the source.
#[component]
pub fn GuildListDMItem(
    channel: Rc<Channel>,
    is_selected: bool,
    class_name: Option<Str>,
    voice_call_active: bool,
    on_hover_start: Callback<Id>,
    on_hover_end: Callback<Id>,
) -> Node {
    let is_group_dm = channel.is_group_dm();
    let recipient =
        channel.recipient_ids.first().filter(|_| !is_group_dm).and_then(|recipient| users().get_user(*recipient));
    if !is_group_dm && recipient.is_none() {
        return Node::Empty;
    }
    jsx! {
        <ResolvedDMListItem
            channel={channel}
            isSelected={is_selected}
            className={class_name}
            voiceCallActive={voice_call_active}
            onHoverStart={on_hover_start}
            onHoverEnd={on_hover_end}
            isGroupDm={is_group_dm}
            recipient={recipient}
        />
    }
}
