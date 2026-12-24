// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/barriers/BarrierComponents.tsx

//! What stands where the composer would be. Without `AccountGateBarrier` and the help with paused messaging,
//! which belong to Fluxer's own accounts.

use base::{tr, Id};
use css::{BarrierComponents as styles, InputWrapper as wrapper_styles, TextareaInput as textarea_styles};
use icons::{ClockIcon, Icon, IconRef, InfoIcon, ProhibitIcon, TimerIcon, WarningCircleIcon, Weight};
use state::channel::channel_follow_utils::follow_descriptor;
use state::slots::{self, BarrierKind};
use state::Channel;
use std::rc::Rc;
use ui::button::{Button, ButtonVariant};
use ui::Trans;
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[component]
pub fn BarrierBase(message: Node, action: Node, icon: Node, channel: Option<Rc<Channel>>) -> Node {
    let has_action = !action.is_empty();
    let status_rail_left = use_ref(|| None::<HtmlElement>);
    jsx! {
        <div
            className={cx![
                wrapper_styles::r#box, wrapper_styles::wrapperSides, textarea_styles::textareaOuter,
                textarea_styles::textareaOuterRow, wrapper_styles::roundedAll
            ]}
            data-flx="channel.barriers.barrier-components.barrier-base.div"
        >
            {channel.map(|channel| jsx! {
                <div className={wrapper_styles::statusRail} data-flx="channel.barriers.barrier-components.barrier-base.status-rail">
                    <div ref={status_rail_left} className={wrapper_styles::statusRailLeft}
                        data-flx="channel.barriers.barrier-components.barrier-base.status-rail-left">
                        <div className={wrapper_styles::statusTypingSlot} data-flx="channel.barriers.barrier-components.barrier-base.typing-slot">
                            {slots::TYPING_USERS_LINE.call((channel.clone(), status_rail_left.into()))}
                        </div>
                        {slots::TYPING_ANNOUNCER.call(channel)}
                    </div>
                </div>
            })}
            <div className={cx![styles::barrierLayout, (!has_action, styles::barrierLayoutNoAction)]}
                data-flx="channel.barriers.barrier-components.barrier-base.barrier-layout">
                <div className={cx![textarea_styles::uploadButtonColumn, textarea_styles::sideButtonPadding]}
                    data-flx="channel.barriers.barrier-components.barrier-base.div--2">
                    <div aria-hidden={true} className={styles::icon} data-flx="channel.barriers.barrier-components.barrier-base.icon">{icon}</div>
                </div>
                <div className={cx![textarea_styles::contentAreaDense, styles::messageArea]}
                    data-flx="channel.barriers.barrier-components.barrier-base.message-area">
                    <div className={styles::message} data-flx="channel.barriers.barrier-components.barrier-base.message">{message}</div>
                </div>
                {has_action.then(|| jsx! {
                    <div className={cx![textarea_styles::buttonContainerDense, textarea_styles::sideButtonPadding, styles::actionArea]}
                        data-flx="channel.barriers.barrier-components.barrier-base.action-area">
                        {action}
                    </div>
                })}
            </div>
        </div>
    }
}

fn format_time(ms: f64) -> Str {
    let seconds = (ms / 1000.0).ceil() as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60).into()
}

/// Counts from the time of its first render.
#[component]
pub fn CountdownTimer(initial_time: f64) -> Node {
    let remaining = use_state(move || initial_time);
    let is_over = remaining.get() <= 0.0;
    use_effect(is_over, move || (!is_over).then(|| Timer::every(1000, move || remaining.update(|ms| *ms = (*ms - 1000.0).max(0.0)))));
    if is_over {
        return Node::Empty;
    }
    jsx! { <div className={styles::timer} data-flx="channel.barriers.barrier-components.countdown-timer.timer">{format_time(remaining.get())}</div> }
}

fn countdown(initial_time: f64) -> Node {
    if initial_time > 0.0 { jsx! { <CountdownTimer initialTime={initial_time} /> } } else { Node::Empty }
}

fn sign(icon: IconRef, data_flx: &'static str) -> Node {
    jsx! { <Icon icon={icon} size={rem_from_px(18)} weight={Weight::Fill} data-flx={data_flx} /> }
}

fn unblock(user: Id) {
    slots::UNBLOCK_USER.call(user);
}

#[component]
pub fn Barrier(kind: BarrierKind, channel: Option<Rc<Channel>>) -> Node {
    let (message, icon, action) = match kind {
        BarrierKind::AccountTooNew(remaining) => (
            jsx! { <Trans>{tr!("Your account is too new to send messages in this community.")}</Trans> },
            sign(ClockIcon::ICON, "channel.barriers.barrier-components.account-too-new-barrier.clock-icon"),
            countdown(remaining),
        ),
        BarrierKind::NotMemberLongEnough(remaining) => (
            jsx! { <Trans>{tr!("You haven't been a member of this community long enough to send messages.")}</Trans> },
            sign(ClockIcon::ICON, "channel.barriers.barrier-components.not-member-long-enough-barrier.clock-icon"),
            countdown(remaining),
        ),
        BarrierKind::AccountLimited => (
            tr!("Messaging is paused on your account. Check your email for a quick step to continue.").into_node(),
            sign(InfoIcon::ICON, "channel.barriers.barrier-components.account-limited-barrier.info-icon"),
            Node::Empty,
        ),
        BarrierKind::SendMessageDisabled => (
            jsx! { <Trans>{tr!("Messaging is temporarily paused in this community.")}</Trans> },
            sign(WarningCircleIcon::ICON, "channel.barriers.barrier-components.send-message-disabled-barrier.warning-circle-icon"),
            Node::Empty,
        ),
        BarrierKind::TimedOut(remaining) => (
            jsx! { <Trans>{tr!("You're timed out. Messaging, reactions, and voice are paused until the timeout expires.")}</Trans> },
            sign(TimerIcon::ICON, "channel.barriers.barrier-components.timeout-barrier.timer-icon"),
            countdown(remaining),
        ),
        BarrierKind::AnnouncementFollow => (
            jsx! { <Trans>{tr!("Follow to get these announcements in a channel you choose.")}</Trans> },
            slots::CHANNEL_ICON.call(slots::ChannelIcon {
                size: None,
                channel: None,
                kind: base::constants::channel_constants::channel_types::GUILD_ANNOUNCEMENT,
                class_name: Str::default(),
                data_flx: "channel.barriers.barrier-components.announcement-follow-barrier.megaphone-simple-icon".into(),
            }),
            channel.clone().map(|channel| jsx! {
                <Button variant={ButtonVariant::Secondary} small onClick={move || slots::OPEN_CHANNEL_FOLLOW.call(channel.id)}
                    data-flx="channel.barriers.barrier-components.announcement-follow-barrier.button.follow">
                    {follow_descriptor()}
                </Button>
            }).unwrap_or_default(),
        ),
        BarrierKind::Default => (
            jsx! { <Trans>{tr!("You can't send messages in this community.")}</Trans> },
            sign(InfoIcon::ICON, "channel.barriers.barrier-components.default-barrier.info-icon"),
            Node::Empty,
        ),
        BarrierKind::SystemDm => (
            tr!("System announcements from {name} staff. You can't reply here.", name = state::runtime_config().product_name()).into_node(),
            sign(InfoIcon::ICON, "channel.barriers.barrier-components.system-dm-barrier.info-icon"),
            Node::Empty,
        ),
        BarrierKind::BlockedUser { user, name } => (
            jsx! { <Trans>{tr!("You have blocked {name}. Unblock them to send messages.", name)}</Trans> },
            sign(ProhibitIcon::ICON, "channel.barriers.barrier-components.blocked-user-barrier.prohibit-icon"),
            jsx! {
                <Button small onClick={move || unblock(user)} data-flx="channel.barriers.barrier-components.blocked-user-barrier.button.unblock">
                    <Trans>{tr!("Unblock")}</Trans>
                </Button>
            },
        ),
    };
    jsx! { <BarrierBase message={message} icon={icon} action={action} channel={channel} /> }
}
