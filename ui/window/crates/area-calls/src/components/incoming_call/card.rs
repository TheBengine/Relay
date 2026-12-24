// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/IncomingCallUI.tsx, without its form for telephones

use super::drag::use_incoming_call_drag;
use super::placement::IncomingCallMode;
use base::tr;
use css::IncomingCallUI as styles;
use icons::{Icon, PhoneDisconnectIcon, PhoneIcon, Weight};
use shared::avatars::Avatar;
use std::rc::Rc;
use ::state::channel::channel_utils::get_dm_display_name;
use ::state::input::keybind_commands::KeybindCommand;
use ::state::input::keybind_utils::format_aria_key_shortcut;
use ::state::slots::{GroupAvatar, GROUP_DM_AVATAR};
use ::state::{input_keybind, Channel, User};
use ui::keybind_hint::{KeyCombo, KeybindHint};
use ui_base::accessibility::{accessibility, announce};
use ui_base::focus_ring::FocusRing;
use ui_base::motion::{self, MotionStyle, Transition};
use ui_base::target;
use ui_base::theme::rem_from_px;
use ui_base::utils::reduced_motion_animation::{reduced_motion_props, MotionAnimation};
use view::prelude::*;

fn floating_motion() -> MotionAnimation {
    MotionAnimation {
        initial: target! { "opacity" => 0, "scale" => 0.97 },
        animate: target! { "opacity" => 1, "scale" => 1 },
        exit: target! { "opacity" => 0, "scale" => 0.98 },
        transition: Transition::tween(0.18).ease([0.32, 0.72, 0.0, 1.0]),
    }
}

fn combo_of(action: KeybindCommand) -> KeyCombo {
    input_keybind().get_by_action(action).combo
}

#[component]
fn CallAction(is_accept: bool, label: Str, combo: KeyCombo, on_click: Callback) -> Node {
    let icon = if is_accept { PhoneIcon::ICON } else { PhoneDisconnectIcon::ICON };
    let shortcut = combo.has_key().then(|| format_aria_key_shortcut(&combo, false)).flatten();
    jsx! {
        <FocusRing offset={-2}>
            <button type="button" className={cx![styles::action, if is_accept { styles::accept } else { styles::decline }]}
                aria-label={label} aria-keyshortcuts={shortcut} onClick={move |_: MouseEvent| on_click.run()}
                data-flx="voice.incoming-call-ui.call-action.action.click.button">
                <Icon icon={icon} size={rem_from_px(20)} weight={Weight::Fill} aria-hidden={true} data-flx="voice.incoming-call-ui.call-action.icon" />
            </button>
        </FocusRing>
    }
}

#[component]
fn Shortcut(label: Str, combo: KeyCombo) -> Node {
    if !combo.has_key() {
        return Node::Empty;
    }
    jsx! {
        <span className={styles::shortcut} data-flx="voice.incoming-call-ui.shortcut.shortcut">
            {label}
            <span className={styles::keys} data-flx="voice.incoming-call-ui.shortcut.keys"><KeybindHint combo={Some(combo)} /></span>
        </span>
    }
}

#[component]
pub fn IncomingCallCard(
    channel: Rc<Channel>,
    initiator: Option<Rc<User>>,
    video: bool,
    mode: IncomingCallMode,
    on_accept: Callback,
    on_decline: Callback,
) -> Node {
    let status_id = use_id();
    let card = use_ref(|| None::<HtmlElement>);
    let drag = use_incoming_call_drag(mode, card);
    let name = get_dm_display_name(&channel);
    let (status, announcement) = if video {
        (tr!("Incoming video call"), tr!("Incoming video call from {name}", name = name.clone()))
    } else {
        (tr!("Incoming call"), tr!("Incoming call from {name}", name = name.clone()))
    };
    let (accept_combo, decline_combo) = (combo_of(KeybindCommand::VoiceAnswerCall), combo_of(KeybindCommand::VoiceDeclineCall));
    let show_shortcuts = !accessibility().hide_keyboard_hints() && (accept_combo.has_key() || decline_combo.has_key());
    use_effect(channel.id, with!((announcement) move || announce(announcement)));
    let avatar = if channel.is_group_dm() {
        GROUP_DM_AVATAR.call(GroupAvatar { channel: channel.clone(), size: 40, hides_status: true })
    } else {
        initiator.map_or(Node::Empty, |user| jsx! { <Avatar user={user} size={40} data-flx="voice.incoming-call-ui.user-avatar" /> })
    };
    let MotionAnimation { initial, animate, exit, transition } = reduced_motion_props(floating_motion(), accessibility().use_reduced_motion());
    let place = MotionStyle::from(style! { "visibility" => if drag.placed { "visible" } else { "hidden" } }).with("x", &drag.x).with("y", &drag.y);
    let on_pointer_down = drag.on_pointer_down;
    jsx! {
        <motion::Div className={styles::floating} style={place} data-flx="voice.incoming-call-ui.floating">
            <motion::Div ref={card} data-flx="voice.incoming-call-ui.card.pointer-down" role="dialog" aria-modal="false"
                aria-label={announcement} aria-describedby={&status_id} data-incoming-call={mode.as_str()}
                className={cx![styles::card, drag.dragging.then_some(styles::dragging)]} onPointerDown={on_pointer_down}
                initial={initial} animate={animate} exit={exit} transition={transition}>
                <div className={styles::row} data-flx="voice.incoming-call-ui.row">
                    <div className={styles::avatar} data-flx="voice.incoming-call-ui.avatar">{avatar}</div>
                    <div className={styles::text} data-flx="voice.incoming-call-ui.text">
                        <div className={styles::name} data-flx="voice.incoming-call-ui.name">
                            <bdi data-flx="voice.incoming-call-ui.bdi">{name}</bdi>
                        </div>
                        <div id={&status_id} className={styles::status} data-flx="voice.incoming-call-ui.status">{status}</div>
                    </div>
                    <div className={styles::actions} data-flx="voice.incoming-call-ui.actions">
                        <CallAction isAccept={false} label={tr!("Decline")} combo={decline_combo.clone()} onClick={on_decline} />
                        <CallAction isAccept={true} label={tr!("Accept")} combo={accept_combo.clone()} onClick={on_accept} />
                    </div>
                </div>
                {show_shortcuts.then(|| jsx! {
                    <div className={styles::shortcuts} aria-hidden={true} data-flx="voice.incoming-call-ui.shortcuts">
                        <Shortcut label={tr!("Decline")} combo={decline_combo} />
                        <Shortcut label={tr!("Accept")} combo={accept_combo} />
                    </div>
                })}
            </motion::Div>
        </motion::Div>
    }
}
