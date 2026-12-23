// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/VoiceParticipantTile.tsx (the pill above and the name below) and
// useStreamSpectators.ts

use super::tile::TileGroup;
use crate::awaiting::with_spectators_popout;
use crate::components::voice_participant_display_state::VoiceParticipantDisplayState;
use crate::engine::connection::connection;
use crate::texts::{voice_deafened_by_moderators_status_label, voice_deafened_status_label, voice_no_speak_permission_label};
use base::time::local_number;
use base::{tr, Id};
use css::{VoiceCallView as call_styles, VoiceParticipantTile as styles};
use icons::{DesktopIcon, DeviceMobileIcon, DotsThreeIcon, EyeIcon, MicrophoneSlashIcon, SpeakerSlashIcon, Weight};
use std::rc::Rc;
use ::state::user::locale_utils::get_formatting_locale;
use ::state::voice::voice_participant_sort_utils::{sort_voice_participant_items_with_snapshot, VoiceParticipantSortSnapshot};
use ::state::{users, voice_states, User};
use ui::utils::keyboard_utils::is_keyboard_activation_key;
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;

pub fn number(value: usize) -> Str {
    local_number(value as f64, &get_formatting_locale(), "{}").into()
}

/// Who watches this shared screen, without the one who shares and this window.
pub fn use_viewers(stream_key: Option<&Str>, streamer: Id) -> Vec<Rc<User>> {
    let snapshot = use_ref(VoiceParticipantSortSnapshot::default);
    let Some(stream_key) = stream_key else { return Vec::new() };
    let own = connection().connection_id();
    let mut watching: Vec<(Rc<User>, Str)> = Vec::new();
    for state in voice_states().get_connection_voice_states() {
        let Some(id) = state.connection_id.cloned() else { continue };
        let watches = state.viewer_stream_keys.cloned().is_some_and(|keys| keys.contains(stream_key));
        if watches && own.as_ref() != Some(&id) && state.user_id != streamer && !watching.iter().any(|(_, known)| *known == id) {
            watching.extend(users().get_user(state.user_id).map(|user| (user, id)));
        }
    }
    let member = |(user, id): &(Rc<User>, Str)| (format!("{}:{id}", user.id).into(), user.id);
    let sorted = snapshot.update(|snapshot| sort_voice_participant_items_with_snapshot(watching, snapshot, None, None, member));
    sorted.into_iter().map(|(user, _)| user).collect()
}

fn group_pill(label: Str, sign: &'static str, count: usize, on_expand: &Callback, flx: &'static str) -> Node {
    let on_expand = on_expand.clone();
    let expand = with!((on_expand) move |e: MouseEvent| {
        e.stop_propagation();
        on_expand.run();
    });
    let on_key = with!((on_expand) move |e: KeyboardEvent| {
        if is_keyboard_activation_key(&e.key()) {
            e.prevent_default();
            e.stop_propagation();
            on_expand.run();
        }
    });
    jsx! {
        <Tooltip text={&label} position={TooltipPosition::Top}>
            <FocusRing offset={-2}>
                <div role="button" tabIndex={0} className={cx![call_styles::tileControlPillSlot, styles::groupExpandPillSlot]}
                    onClick={expand} onKeyDown={on_key} aria-label={&label} data-flx={flx}>
                    <span className={styles::groupExpandPillSign}
                        data-flx="voice.voice-participant-tile.voice-participant-tile-inner.group-expand-pill-sign">{sign}</span>
                    {number(count)}
                </div>
            </FocusRing>
        </Tooltip>
    }
}

/// The other devices of this person and how many watch.
#[component]
pub fn TilePills(group: Option<TileGroup>, viewers: Vec<Rc<User>>, guild: Option<Id>, channel: Option<Id>) -> Node {
    let collapse = group.as_ref().filter(|group| group.is_expanded && group.is_primary && group.device_connection_count > 1);
    let expand = group.as_ref().filter(|group| group.hidden_connection_count > 0);
    if collapse.is_none() && expand.is_none() && viewers.is_empty() {
        return Node::Empty;
    }
    jsx! {
        <div className={cx![call_styles::tileControlPill, (!viewers.is_empty()).then_some(call_styles::tileControlPillPersistent)]}
            data-flx="voice.voice-participant-tile.voice-participant-tile-inner.tile-control-pill">
            {collapse.map(|group| group_pill(
                tr!("Collapse devices"), "-", group.device_connection_count, &group.on_expand,
                "voice.voice-participant-tile.voice-participant-tile-inner.group-collapse-pill",
            ))}
            {expand.map(|group| group_pill(
                tr!("{count, plural, one {Expand # other device} other {Expand # other devices}}", count = group.hidden_connection_count),
                "+", group.hidden_connection_count, &group.on_expand,
                "voice.voice-participant-tile.voice-participant-tile-inner.group-expand-pill",
            ))}
            {(!viewers.is_empty()).then(|| with_spectators_popout(&viewers, guild, channel, None, jsx! {
                <div className={cx![call_styles::tileControlPillSlot, call_styles::tileControlPillViewerSlot]} role="img"
                    aria-label={tr!("{length, plural, one {# watching} other {# watching}}", length = viewers.len())}
                    data-flx="voice.voice-participant-tile.voice-participant-tile-inner.viewer-count">
                    <EyeIcon weight={Weight::Fill} className={styles::tilePillIcon}
                        data-flx="voice.voice-participant-tile.voice-participant-tile-inner.viewer-icon" />
                    <span data-flx="voice.voice-participant-tile.voice-participant-tile-inner.viewer-count-text">{number(viewers.len())}</span>
                </div>
            }))}
        </div>
    }
}

/// `on_menu`: the button with three dots, for others only.
#[component]
pub fn TileMetadata(
    name: Str,
    shown: VoiceParticipantDisplayState,
    is_moderator_or_permission_muted: bool,
    permission_muted: bool,
    is_current_user: bool,
    is_mobile: bool,
    on_menu: Option<Callback<MouseEvent>>,
) -> Node {
    let mute_label = if shown.guild_mute {
        tr!("Muted by moderators")
    } else if permission_muted {
        voice_no_speak_permission_label(is_current_user)
    } else {
        tr!("Muted")
    };
    let deafen_label = if shown.guild_deaf {
        voice_deafened_by_moderators_status_label(is_current_user)
    } else {
        voice_deafened_status_label(is_current_user)
    };
    let color = |is_red: bool| if is_red { styles::participantIconRed } else { styles::participantIconMuted };
    let menu = on_menu.map(|on_menu| jsx! {
        <FocusRing offset={-2} data-flx="voice.voice-participant-tile.voice-participant-tile-inner.focus-ring.menu">
            <div role="button" tabIndex={0} className={call_styles::participantMetadataMenuButton}
                onClick={move |e: MouseEvent| {
                    e.stop_propagation();
                    on_menu.call(e);
                }}
                onKeyDown={|e: KeyboardEvent| {
                    if !is_keyboard_activation_key(&e.key()) {
                        return;
                    }
                    e.prevent_default();
                    e.stop_propagation();
                    e.current::<HtmlElement>().click();
                }}
                aria-label={tr!("Participant options for {participantDisplayName}", participantDisplayName = &name)} aria-haspopup="menu"
                data-flx="voice.voice-participant-tile.voice-participant-tile-inner.menu-button">
                <DotsThreeIcon weight={Weight::Bold} className={styles::tilePillIcon}
                    data-flx="voice.voice-participant-tile.voice-participant-tile-inner.menu-button-icon" />
            </div>
        </FocusRing>
    });
    let device = if is_mobile {
        jsx! { <DeviceMobileIcon weight={Weight::Bold} className={styles::participantIconWhite}
            data-flx="voice.voice-participant-tile.voice-participant-tile-inner.participant-icon-white" /> }
    } else {
        jsx! { <DesktopIcon weight={Weight::Bold} className={styles::participantIconWhite}
            data-flx="voice.voice-participant-tile.voice-participant-tile-inner.participant-icon-white--2" /> }
    };
    jsx! {
        <div className={call_styles::lkParticipantMetadata} data-flx="voice.voice-participant-tile.voice-participant-tile-inner.div">
            <div className={call_styles::lkParticipantMetadataItem} data-flx="voice.voice-participant-tile.voice-participant-tile-inner.div--2">
                {menu}
                <div className={call_styles::lkParticipantIcons} data-flx="voice.voice-participant-tile.voice-participant-tile-inner.div--3">
                    {(shown.guild_mute || shown.self_mute).then(|| jsx! {
                        <Tooltip text={mute_label} position={TooltipPosition::Top}>
                            <MicrophoneSlashIcon weight={Weight::Fill} className={color(is_moderator_or_permission_muted)}
                                data-flx="voice.voice-participant-tile.voice-participant-tile-inner.participant-icon" />
                        </Tooltip>
                    })}
                    {(shown.guild_deaf || shown.self_deaf).then(|| jsx! {
                        <Tooltip text={deafen_label} position={TooltipPosition::Top}>
                            <SpeakerSlashIcon weight={Weight::Fill} className={color(shown.guild_deaf)}
                                data-flx="voice.voice-participant-tile.voice-participant-tile-inner.participant-icon--2" />
                        </Tooltip>
                    })}
                    <Tooltip text={if is_mobile { tr!("Mobile device") } else { tr!("Desktop device") }} position={TooltipPosition::Top}>
                        {device}
                    </Tooltip>
                </div>
                <div className={call_styles::participantMetadataLabel} data-flx="voice.voice-participant-tile.voice-participant-tile-inner.div--4">
                    <Tooltip text={&name} position={TooltipPosition::Top}>
                        <span className={cx![styles::participantNameText, call_styles::participantName]}
                            data-flx="voice.voice-participant-tile.voice-participant-tile-inner.participant-name-text">{&name}</span>
                    </Tooltip>
                </div>
            </div>
        </div>
    }
}
