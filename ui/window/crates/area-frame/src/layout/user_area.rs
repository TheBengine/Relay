// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/UserArea.tsx

// Without the "stage ended" slot (Relay has no stages), the start draft of a stage and SkeletonLayoutMemory.
// Microphones and speakers for the menu are looked up by the menu itself (area-calls).

use super::user_area_state::{microphone_label, select_user_area_microphone_state, speaker_label, MicrophoneSignals};
use crate::stores::user_area::{
    has_custom_status, network_online, nickname, open_context_menu, popout_open, presence_status, privacy_setup_pending,
    push_to_mute_effective, push_to_mute_held, push_to_talk_effective, push_to_talk_key, shortcut, tag_for_streamer_mode,
    NotificationDot, Popout, StatusAwareAvatar,
};
use crate::hooks::use_context_menu_hover_state::use_context_menu_hover_state;
use base::constants::status_constants::status_types::OFFLINE;
use base::tr;
use css::UserArea as styles;
use icons::{GearIcon, MicrophoneIcon, MicrophoneSlashIcon, SpeakerHighIcon, SpeakerSlashIcon, Weight};
use state::slots::{self, CustomStatusShown, MenuFor};
use state::User;
use std::rc::Rc;
use ui::components::focus_ring_wrapper::FocusRingWrapper;
use ui::keybind_hint::TooltipWithKeybind;
use ui::utils::status_types::status_type_label;
use ui::Tooltip;
use ui_base::focus_ring::FocusRing;
use ui_base::utils::js::round;
use view::prelude::*;

const VOICE_CONNECTION_HEIGHT_VARIABLE: &str = "--layout-voice-connection-height";

fn resize_observer_entry_block_size(entry: &web::ResizeObserverEntry) -> f64 {
    let first = entry.border_box_size().get(0);
    if first.is_undefined() {
        return entry.content_rect().height();
    }
    first.unchecked_into::<web::ResizeObserverSize>().block_size()
}

fn open_voice_audio_settings_menu(event: MouseEvent) {
    event.prevent_default();
    event.stop_propagation();
    open_context_menu(&event, |on_close| slots::VOICE_AUDIO_SETTINGS_MENU.call(MenuFor { about: (), on_close }));
}

fn open_settings_menu(event: MouseEvent) {
    event.prevent_default();
    event.stop_propagation();
    open_context_menu(&event, |on_close| slots::SETTINGS_CONTEXT_MENU.call(MenuFor { about: (), on_close }));
}

/// Tells the page how high the voice panel is, so that the lists above keep that much free.
fn use_voice_connection_height(panel_shown: bool, panel: Ref<Option<HtmlElement>>) {
    let known_height = use_ref(|| None::<f64>);
    let pending_height = use_ref(|| None::<f64>);
    let frame = use_ref(|| None::<Frame>);
    use_effect(panel_shown, move || {
        let root = dom::document().document_element()?.unchecked_into::<HtmlElement>().style();
        let clear_height = with!((root) move || {
            known_height.set(None);
            let _ = root.remove_property(VOICE_CONNECTION_HEIGHT_VARIABLE);
        });
        let Some(element) = panel.get().filter(|_| panel_shown) else {
            clear_height();
            return None;
        };
        let apply_height = with!((clear_height) move |height: f64| {
            let rounded = round(height);
            if rounded <= 0.0 {
                clear_height();
            } else if known_height.get() != Some(rounded) {
                known_height.set(Some(rounded));
                let _ = root.set_property(VOICE_CONNECTION_HEIGHT_VARIABLE, &px(rounded));
            }
        });
        let watch = ResizeWatch::new(&[&element], move |entries| {
            let Some(entry) = entries.first() else { return };
            if pending_height.replace(Some(resize_observer_entry_block_size(entry))).is_some() {
                return;
            }
            let apply_height = apply_height.clone();
            frame.set(Some(Frame::next(move |_| {
                if let Some(height) = pending_height.take() {
                    apply_height(height);
                }
            })));
        });
        Some(move || {
            drop(watch);
            frame.set(None);
            pending_height.set(None);
            clear_height();
        })
    });
}

#[component]
pub fn UserArea(user: Rc<User>) -> Node {
    let audio = slots::OWN_AUDIO.call(());
    let is_popout_open = popout_open("user-area");
    let online = network_online();
    let voice_connection_ref = use_ref(|| None::<HtmlElement>);
    let mic_button_ref = use_ref(|| None::<HtmlElement>);
    let mic_ring_ref = use_ref(|| None::<HtmlElement>);
    let speaker_button_ref = use_ref(|| None::<HtmlElement>);
    let speaker_ring_ref = use_ref(|| None::<HtmlElement>);
    let settings_button_ref = use_ref(|| None::<HtmlElement>);
    let mic_context_menu_open = use_context_menu_hover_state(mic_button_ref, true);
    let speaker_context_menu_open = use_context_menu_hover_state(speaker_button_ref, true);
    let settings_context_menu_open = use_context_menu_hover_state(settings_button_ref, true);
    let privacy_setup_pending = privacy_setup_pending();
    let settings_label =
        if privacy_setup_pending { tr!("User settings, privacy review needed") } else { tr!("User settings") };
    let has_voice_connection = slots::VOICE_CONNECTION.call(()).channel.is_some();
    use_voice_connection_height(has_voice_connection, voice_connection_ref);

    let signals = MicrophoneSignals {
        audio,
        is_push_to_talk_effective: push_to_talk_effective(),
        is_push_to_mute_effective: push_to_mute_effective(),
        is_push_to_mute_held: push_to_mute_held(),
    };
    let microphone = select_user_area_microphone_state(&signals);
    let effective_muted = microphone.effective_muted;
    let is_mute_toggle_locked = microphone.mute_toggle_locked;
    let mic_label = microphone_label(&signals, push_to_talk_key);
    let is_guild_deafened = audio.guild_deafened;
    let speaker_off = audio.deafened || is_guild_deafened;
    let speaker_label = speaker_label(&audio);
    let display_name = nickname(&user);
    let (mic_tooltip, speaker_tooltip, settings_tooltip) = (mic_label.clone(), speaker_label.clone(), settings_label.clone());
    let shortcut_unless = |locked: bool, action| if locked { None } else { shortcut(action) };

    jsx! {
        <section className={styles::userAreaInnerWrapper} aria-label={tr!("User controls")} data-jump-section="user-area"
            data-flx="app.user-area.user-area-inner.section">
            {has_voice_connection.then(|| jsx! {
                <div ref={voice_connection_ref} data-flx="app.user-area.user-area-inner.div">
                    <div className={styles::voiceConnectionWrapper} data-flx="app.user-area.user-area-inner.voice-connection-wrapper">
                        {slots::VOICE_CONNECTION_STATUS.call(())}
                    </div>
                </div>
            })}
            {slots::RELAY_ROUTE_SIGN.is_filled().then(|| slots::RELAY_ROUTE_SIGN.call(styles::voiceConnectionWrapper))}
            <div className={styles::userAreaContainer} data-flx="app.user-area.user-area-inner.user-area-container">
                <Popout data-flx="app.user-area.user-area-inner.popout" uniqueId={"user-area"}
                    render={|_: ui_base::popover::PopoutRender| slots::USER_AREA_POPOUT.call(())} containerClass={styles::popoutContainer}
                    position={ui_base::floating::Placement::TOP} offsetMainAxis={12.0}>
                    <FocusRingWrapper focusRingOffset={-2.0} data-flx="app.user-area.user-area-inner.focus-ring-wrapper">
                        <div className={cx![styles::userInfo, (is_popout_open, styles::active)]} role="button"
                            aria-label={tr!("Open user menu for {displayName}", displayName = &display_name)}
                            aria-haspopup="dialog" aria-expanded={is_popout_open} tabIndex={0} data-jump-section-entry="true"
                            data-flx="app.user-area.user-area-inner.user-info">
                            <StatusAwareAvatar user={user.clone()} size={32}
                                status={(!online).then_some(Str::Static(OFFLINE))} />
                            <div className={styles::userInfoText} data-flx="app.user-area.user-area-inner.user-info-text">
                                <div className={styles::userName} data-flx="app.user-area.user-area-inner.user-name">
                                    {display_name}
                                </div>
                                <div className={styles::userStatus} data-flx="app.user-area.user-area-inner.user-status">
                                    <div className={cx![styles::hoverRoll, (is_popout_open, styles::forceHover)]}
                                        data-flx="app.user-area.user-area-inner.hover-roll">
                                        <div className={styles::hovered} data-flx="app.user-area.user-area-inner.hovered">
                                            {tag_for_streamer_mode(&user)}
                                        </div>
                                        <div className={styles::defaultState} data-flx="app.user-area.user-area-inner.default-state">
                                            {if has_custom_status(user.id) {
                                                slots::CUSTOM_STATUS.call(CustomStatusShown {
                                                    user: user.id,
                                                    class_name: Some(styles::userCustomStatus),
                                                    show_tooltip: true,
                                                    constrained: true,
                                                    animate_on_parent_hover: true,
                                                })
                                            } else {
                                                let status = if online { presence_status(user.id) } else { Str::Static(OFFLINE) };
                                                jsx! {
                                                    <span className={styles::userStatusLabel} data-flx="app.user-area.user-area-inner.user-status-label">
                                                        {status_type_label(&status)}
                                                    </span>
                                                }
                                            }}
                                        </div>
                                    </div>
                                </div>
                            </div>
                        </div>
                    </FocusRingWrapper>
                </Popout>
                <div className={styles::controlsContainer} data-flx="app.user-area.user-area-inner.controls-container">
                    <Tooltip data-flx="app.user-area.user-area-inner.tooltip"
                        text={move || jsx! {
                            <TooltipWithKeybind label={mic_tooltip.clone()} combo={shortcut_unless(is_mute_toggle_locked, "voice_toggle_mute")} />
                        }}>
                        <FocusRing offset={-2} enabled={!is_mute_toggle_locked} focusTarget={mic_button_ref} ringTarget={mic_ring_ref}
                            data-flx="app.user-area.user-area-inner.focus-ring">
                            <div ref={mic_ring_ref} data-flx="app.user-area.user-area-inner.div--2">
                                <button ref={mic_button_ref} type="button" aria-label={mic_label}
                                    className={cx![
                                        styles::controlButton,
                                        (effective_muted, styles::active),
                                        (is_mute_toggle_locked, styles::disabled),
                                        (mic_context_menu_open, styles::contextMenuHover),
                                    ]}
                                    onClick={(!is_mute_toggle_locked).then_some(|| slots::TOGGLE_SELF_MUTE.call(()))}
                                    onContextMenu={open_voice_audio_settings_menu} disabled={is_mute_toggle_locked}
                                    data-flx="app.user-area.user-area-inner.control-button.mute">
                                    {if effective_muted {
                                        jsx! {
                                            <MicrophoneSlashIcon weight={Weight::Fill} className={styles::controlIcon}
                                                data-flx="app.user-area.user-area-inner.control-icon" />
                                        }
                                    } else {
                                        jsx! {
                                            <MicrophoneIcon weight={Weight::Fill} className={styles::controlIcon}
                                                data-flx="app.user-area.user-area-inner.control-icon--2" />
                                        }
                                    }}
                                </button>
                            </div>
                        </FocusRing>
                    </Tooltip>
                    <Tooltip data-flx="app.user-area.user-area-inner.tooltip--2"
                        text={move || jsx! {
                            <TooltipWithKeybind label={speaker_tooltip.clone()} combo={shortcut_unless(is_guild_deafened, "voice_toggle_deafen")} />
                        }}>
                        <FocusRing offset={-2} enabled={!is_guild_deafened} focusTarget={speaker_button_ref} ringTarget={speaker_ring_ref}
                            data-flx="app.user-area.user-area-inner.focus-ring--2">
                            <div ref={speaker_ring_ref} data-flx="app.user-area.user-area-inner.div--3">
                                <button ref={speaker_button_ref} type="button" aria-label={speaker_label}
                                    className={cx![
                                        styles::controlButton,
                                        (speaker_off, styles::active),
                                        (is_guild_deafened, styles::disabled),
                                        (speaker_context_menu_open, styles::contextMenuHover),
                                    ]}
                                    onClick={(!is_guild_deafened).then_some(|| slots::TOGGLE_SELF_DEAFEN.call(()))}
                                    onContextMenu={open_voice_audio_settings_menu} disabled={is_guild_deafened}
                                    data-flx="app.user-area.user-area-inner.control-button.deafen">
                                    {if speaker_off {
                                        jsx! { <SpeakerSlashIcon className={styles::controlIcon} data-flx="app.user-area.user-area-inner.control-icon--3" /> }
                                    } else {
                                        jsx! { <SpeakerHighIcon className={styles::controlIcon} data-flx="app.user-area.user-area-inner.control-icon--4" /> }
                                    }}
                                </button>
                            </div>
                        </FocusRing>
                    </Tooltip>
                    <Tooltip data-flx="app.user-area.user-area-inner.tooltip--3"
                        text={move || jsx! { <TooltipWithKeybind label={settings_tooltip.clone()} combo={shortcut("system_toggle_settings")} /> }}>
                        <FocusRing offset={-2} data-flx="app.user-area.user-area-inner.focus-ring--3">
                            <button ref={settings_button_ref} type="button" aria-label={settings_label}
                                className={cx![styles::controlButton, (settings_context_menu_open, styles::contextMenuHover)]}
                                onClick={|| slots::OPEN_USER_SETTINGS.call(None)} onContextMenu={open_settings_menu}
                                data-flx="app.user-area.user-area-inner.control-button.settings-click">
                                <GearIcon className={cx![styles::controlIcon, (privacy_setup_pending, styles::controlIconWithDot)]}
                                    data-flx="app.user-area.user-area-inner.control-icon--5" />
                                {privacy_setup_pending.then(|| jsx! {
                                    <NotificationDot className={styles::controlDot} data-flx="app.user-area.user-area-inner.privacy-review-dot" />
                                })}
                            </button>
                        </FocusRing>
                    </Tooltip>
                </div>
            </div>
        </section>
    }
}
