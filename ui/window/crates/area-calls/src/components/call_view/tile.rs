// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/{VoiceParticipantTile.tsx, VoiceParticipantTileStateMachine.ts,
// useStreamSpectators.ts, useScreenShareWatchFailure.ts}

use super::stream_info_pill::{use_stream_track_info, StreamInfoPill};
use super::tile_info::{TileMetadata, TilePills};
use super::tile_parts::{get_placeholder_avatar_color, CameraHiddenOverlay, DimmedPlaceholder, ScreenShareBufferingFrame, TileAvatar, WatchStreamOverlay};
use super::tracks::TrackRef;
use super::video::{use_own_screen_share_preview, VideoTrack};
use crate::components::stream_spectators_popout::use_stream_spectators;
use crate::hooks::stream_preview::{can_view_stream_preview, use_stream_preview};
use crate::menus::{DeviceGroup, MenuSource, MenuSurface, VoiceParticipantMenu, open_voice_participant_menu};
use crate::components::voice_participant_display_state::{resolve_voice_participant_display_state, OwnState};
use crate::engine::connection::connection;
use crate::engine::stream_keys::get_stream_key;
use crate::engine::stream_watch::stream_watch;
use crate::hooks::stream_watch::{is_connected_to, use_stream_watch_state};
use crate::relay::participants::{participants, relay_stream_key, VideoSource};
use crate::state::call_media_prefs::call_media_prefs;
use crate::state::voice_call_layout::{voice_call_layout, PinnedSource};
use crate::state::voice_settings::{voice_settings, ViewSetting};
use base::tr;
use css::{VoiceCallView as call_styles, VoiceParticipantTile as styles};
use icons::{EyeIcon, PauseIcon, VideoCameraSlashIcon, Weight};
use shared::controls::LongPressable;
use shared::live_badge::LiveBadge;
use shared::use_context_menu_hover_state::use_context_menu_hover_state;
use std::rc::Rc;
use ::state::user::nickname_utils::get_nickname;
use ::state::voice::voice_permission_utils::is_participant_voice_permission_muted;
use ::state::{guild_members, users, voice_states, Channel};
use ui::utils::keyboard_utils::is_keyboard_activation_key;
use ui::{Button, ButtonVariant};
use ui_base::accessibility::accessibility;
use ui_base::focus_ring::FocusRing;
use view::prelude::*;
use view::web::HtmlVideoElement;

/// `VoiceMediaGraphDeadlines.ts`
const WATCH_ATTEMPT_TIMEOUT_MS: i32 = 15_000;
/// `ScreenShareWatchErrorCode`
const SUBSCRIPTION_ATTACH_TIMEOUT_CODE: i32 = -2302;
const FIRST_FRAME_TIMEOUT_CODE: i32 = -2303;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TilePresentation {
    #[default]
    Grid,
    FocusMain,
    FocusSecondary,
}
impl TilePresentation {
    fn name(self) -> &'static str {
        match self {
            Self::Grid => "grid",
            Self::FocusMain => "focus-main",
            Self::FocusSecondary => "focus-secondary",
        }
    }
}

/// `VoiceTileGroupContext`: the other connections of the same person.
#[derive(Clone, PartialEq)]
pub struct TileGroup {
    pub hidden_connection_count: usize,
    pub device_connection_count: usize,
    pub is_expanded: bool,
    pub is_primary: bool,
    pub on_expand: Callback,
}

/// What a shared screen of somebody else shows in place of the picture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScreenShareState {
    Idle,
    Buffering,
    WatchFailed,
    StreamEnded,
    WatchPrompt,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ScreenShareSignals {
    pub is_remote_screen: bool,
    pub is_focus_tile: bool,
    pub is_published: bool,
    pub is_watching: bool,
    pub has_failed: bool,
    pub has_rendered: bool,
}
impl ScreenShareState {
    pub fn select(signals: ScreenShareSignals) -> Self {
        let ScreenShareSignals { is_remote_screen, is_focus_tile, is_published, is_watching, has_failed, has_rendered } = signals;
        match (is_remote_screen, is_watching) {
            (false, _) => Self::Idle,
            (_, true) if has_failed => Self::WatchFailed,
            (_, true) if is_published && !has_rendered => Self::Buffering,
            (_, true) if !is_published && !is_focus_tile => Self::StreamEnded,
            (_, false) if is_published && !is_focus_tile => Self::WatchPrompt,
            _ => Self::Idle,
        }
    }
}

/// One person, or one shared screen, of the call.
#[component]
pub fn VoiceParticipantTile(
    track: TrackRef,
    channel: Rc<Channel>,
    is_pinned: bool,
    show_focus_indicator: bool,
    /// `showParticipantMetadata` turned round
    hide_metadata: bool,
    /// The small place of what the large picture shows.
    render_focused_placeholder: bool,
    presentation: TilePresentation,
    group: Option<TileGroup>,
) -> Node {
    let (guild, channel_id) = (channel.guild_id, Some(channel.id));
    let TrackRef { participant, source, published } = track.clone();
    let identity = participant.identity.clone();
    let connection_id = participant.connection.clone();
    let user = users().get_user(participant.user);
    let is_current_user = users().current_user_id() == Some(participant.user);
    let voice_state = voice_states().get_voice_state_by_connection_id(&connection_id);
    let in_call = participants().get(participant.user, &connection_id);
    let is_local = participant.is_local;
    let permission_muted = is_participant_voice_permission_muted(voice_state.as_deref(), guild, channel_id, is_current_user);
    let shown = resolve_voice_participant_display_state(
        in_call.as_ref(),
        voice_state.as_deref(),
        is_local.then(OwnState::now),
        permission_muted,
    );
    let is_grid_tile = presentation == TilePresentation::Grid;
    let is_screen_share = source == VideoSource::ScreenShare;
    let is_camera_tile = !is_screen_share;
    let is_own_screen_share = is_screen_share && is_local;
    let is_placeholder = render_focused_placeholder;
    let settings = voice_settings();
    let is_own_camera_hidden = is_local && is_current_user && is_camera_tile && !settings.is(ViewSetting::ShowMyOwnCamera);
    let call_id = connection().connection_id();
    let is_camera_disabled = is_camera_tile && call_id.is_some_and(|call| call_media_prefs().is_video_disabled(&call, &identity));
    let stream_key = get_stream_key(guild, channel_id, &connection_id);
    let watch = use_stream_watch_state(stream_key.clone(), guild, channel_id);
    let is_watching = is_connected_to(guild, channel_id) && stream_watch().is_watched(&stream_key);
    let watched_streams = stream_watch().keys().len();

    // Relay names pictures by person, and the first connection of a person has them.
    let is_live = is_local || participants().is_live(participant.user, source);
    let has_video = published && is_live && !is_camera_disabled;
    let video = use_ref(|| None::<HtmlVideoElement>);
    let has_rendered = use_state(|| false);
    use_effect(has_video, move || {
        if !has_video {
            has_rendered.set(false);
        }
    });
    let on_frame = use_callback((), move |()| has_rendered.set(true));
    let has_failed = use_state(|| false);
    let is_attempt = is_screen_share && !is_local && !is_placeholder && is_watching && published && !has_rendered.get();
    use_effect((is_attempt, stream_key.clone()), move || {
        has_failed.set(false);
        is_attempt.then(|| Timer::after(WATCH_ATTEMPT_TIMEOUT_MS, move || has_failed.set(true)))
    });
    let screen_state = ScreenShareState::select(ScreenShareSignals {
        is_remote_screen: is_screen_share && !is_local && !is_placeholder,
        is_focus_tile: !is_grid_tile,
        is_published: published,
        is_watching,
        has_failed: has_failed.get(),
        has_rendered: has_rendered.get(),
    });
    let is_camera_active = is_camera_tile && (published || shown.camera_on);
    let is_camera_buffering = is_camera_tile
        && !is_placeholder
        && !is_camera_disabled
        && !is_own_camera_hidden
        && is_camera_active
        && (!has_video || !has_rendered.get());

    let own_preview = use_own_screen_share_preview(
        is_own_screen_share,
        settings.is(ViewSetting::PauseOwnScreenSharePreviewOnUnfocus),
        video,
    );
    let viewers = use_stream_spectators(is_screen_share.then_some(&stream_key), participant.user);
    let wants_preview = is_screen_share && !is_local && !is_live && !is_watching && !is_placeholder;
    let preview_url = use_stream_preview(wants_preview && can_view_stream_preview(guild, channel_id), &stream_key).url;

    let member = guild.and_then(|guild| guild_members().get_member(guild, participant.user));
    let color = get_placeholder_avatar_color(user.as_deref(), member.as_deref());
    let background = Str::from(format!("color-mix(in srgb, {color} 40%, var(--voice-surface-1, #151517))"));
    let name = user.as_ref().map(|user| get_nickname(user, guild, channel_id)).filter(|name| !name.is_empty());
    let name = name.unwrap_or_else(|| tr!("Unknown user"));

    let tile_ref = use_ref(|| None::<web::Element>);
    let is_menu_open = use_context_menu_hover_state(tile_ref, true);
    let layout = voice_call_layout();
    let is_focused_on_this = layout.pinned_participant_identity().as_ref() == Some(&identity)
        && layout.pinned_participant_source().is_none_or(|pinned| pinned == source.pinned());

    let start_watching = Callback::new(with!((watch, identity) move |()| {
        watch.start_watching();
        voice_call_layout().set_pinned_participant(Some(identity.clone()), Some(PinnedSource::ScreenShare));
    }));
    let stop_watching = Callback::new(with!((watch) move |()| watch.stop_watching()));
    let menu_source = match (is_screen_share, is_own_screen_share, is_watching) {
        (false, ..) if is_camera_active => MenuSource::Camera,
        (false, ..) => MenuSource::Participant,
        (_, true, _) => MenuSource::OwnScreenShare,
        (_, _, true) => MenuSource::WatchedScreenShare { on_stop_watching: stop_watching.clone() },
        _ => MenuSource::UnwatchedScreenShare { on_watch: start_watching.clone() },
    };
    let is_grouped_item = is_current_user
        && guild.is_some()
        && voice_states().get_voice_states_of_user(participant.user).iter().filter(|state| state.guild_id.cloned() == guild).count() > 1;
    let open_menu = Callback::new(with!((user, name, connection_id, group) move |e: MouseEvent| {
        let Some(user) = user.clone() else { return };
        open_voice_participant_menu(&e, VoiceParticipantMenu {
            user,
            guild,
            connection: Some(connection_id.clone()),
            surface: MenuSurface::CallTile,
            source: menu_source.clone(),
            is_grouped_item,
            is_parent_grouped_item: false,
            group_contains_local_connection: false,
            device_group: group.as_ref().map(|group| DeviceGroup {
                hidden_connection_count: group.hidden_connection_count,
                device_connection_count: group.device_connection_count,
                is_expanded: group.is_expanded,
                on_toggle: group.on_expand.clone(),
            }),
        });
    }));
    let activate = Callback::new(with!((identity, start_watching) move |()| {
        if screen_state == ScreenShareState::WatchPrompt {
            start_watching.run();
        } else if is_focused_on_this {
            voice_call_layout().set_pinned_participant(None, None);
        } else {
            voice_call_layout().set_pinned_participant(Some(identity.clone()), Some(source.pinned()));
        }
    }));
    let on_key_down = with!((activate) move |e: KeyboardEvent| {
        if is_keyboard_activation_key(&e.key()) {
            e.prevent_default();
            e.stop_propagation();
            activate.run();
        }
    });

    let hides_own_screen = own_preview.is_paused;
    let shows_picture = has_video && !hides_own_screen;
    let is_avatar_only = (is_placeholder || !shows_picture) && !is_screen_share;
    let shows_speaking = !is_placeholder && shown.speaking && !is_screen_share && !is_avatar_only;
    let video_muted = is_placeholder || !has_video || (hides_own_screen && own_preview.frozen_frame_url.is_none());
    let screen_placeholder = |live: bool| jsx! {
        <DimmedPlaceholder user={user.clone()} guild={guild} isScreen={is_screen_share} showLiveBadge={live} background={background.clone()} />
    };
    let media = if is_placeholder {
        screen_placeholder(is_screen_share)
    } else if shows_picture {
        let mirrored = is_camera_tile && is_local && settings.is(ViewSetting::MirrorCamera);
        jsx! { <VideoTrack track={track.clone()} video={video} onFrame={on_frame} className={mirrored.then(|| styles::mirroredVideo.into())} /> }
    } else if let (true, Some(url)) = (hides_own_screen, &own_preview.frozen_frame_url) {
        jsx! { <img src={url} alt="" className={styles::frozenFrame} data-flx="voice.voice-participant-tile.media-node.frozen-frame" /> }
    } else if hides_own_screen {
        jsx! { <div className={styles::frozenFrame} data-flx="voice.voice-participant-tile.media-node.paused-preview-frame" /> }
    } else if is_screen_share && !is_local {
        match &preview_url {
            Some(url) => jsx! {
                <img src={url} alt="" className={styles::screensharePreviewBackground}
                    data-flx="voice.voice-participant-tile.media-node.screenshare-preview-background" />
            },
            None => jsx! {
                <div className={styles::streamPreviewUnavailableSurface}
                    data-flx="voice.voice-participant-tile.media-node.stream-preview-unavailable-surface" />
            },
        }
    } else if is_screen_share {
        screen_placeholder(false)
    } else {
        let animate = shown.speaking && !accessibility().use_reduced_motion();
        jsx! {
            <div style={style! { "background-color" => &background }} className={call_styles::lkParticipantPlaceholder}
                data-flx="voice.voice-participant-tile.media-node.div">
                <TileAvatar user={user.clone()} guild={guild} isSpeaking={shown.speaking} animate={animate}
                    flx="voice.voice-participant-tile.media-node" />
            </div>
        }
    };
    let failed_title = tr!("Watching failed :(");
    let failed_subtext = tr!("error code {code}", code = if is_live { FIRST_FRAME_TIMEOUT_CODE } else { SUBSCRIPTION_ATTACH_TIMEOUT_CODE });
    // Relay's engine publishes no track the page can see, so the present window says "muted" for this device always.
    let muted = is_local || participant.muted;
    let is_seen_in_grid = is_screen_share && !is_local && is_grid_tile && has_video;
    let track_info = use_stream_track_info(is_seen_in_grid.then(|| relay_stream_key(participant.user, source)));
    let watch_click = Callback::new(with!((start_watching) move |e: MouseEvent| {
        e.stop_propagation();
        start_watching.run();
    }));
    let add_click = Callback::new(with!((watch) move |e: MouseEvent| {
        e.stop_propagation();
        watch.add_stream();
    }));
    let end_click = Callback::new(move |e: MouseEvent| {
        e.stop_propagation();
        stop_watching.run();
    });
    let shows_info = is_screen_share
        && is_grid_tile
        && !is_placeholder
        && !hides_own_screen
        && !matches!(screen_state, ScreenShareState::StreamEnded | ScreenShareState::WatchFailed);
    let paused = || jsx! {
        <div className={cx![styles::selfStreamOverlay, styles::paused]}
            data-flx="voice.voice-participant-tile.voice-participant-tile-inner.self-stream-overlay">
            <div className={styles::selfStreamPreviewPaused}
                data-flx="voice.voice-participant-tile.voice-participant-tile-inner.self-stream-preview-paused">
                <PauseIcon weight={Weight::Fill} className={styles::pausedIcon}
                    data-flx="voice.voice-participant-tile.voice-participant-tile-inner.paused-icon" />
                <span className={styles::pausedText} data-flx="voice.voice-participant-tile.voice-participant-tile-inner.paused-text">
                    {tr!("Preview paused to save resources")}
                </span>
                <span className={styles::pausedSubtext} data-flx="voice.voice-participant-tile.voice-participant-tile-inner.paused-subtext">
                    {tr!("Your stream is still live")}
                </span>
            </div>
        </div>
    };
    jsx! {
        <FocusRing offset={-2} data-flx="voice.voice-participant-tile.voice-participant-tile-inner.focus-ring">
            <LongPressable ref={tile_ref}
                className={cx![
                    call_styles::lkParticipantTile, "lk-participant-tile", is_pinned.then_some(call_styles::pinnedParticipant),
                    styles::cursorPointer, is_menu_open.then_some(call_styles::tileContextMenuActive),
                ]}
                data-flx="voice.voice-participant-tile.voice-participant-tile-inner.cursor-pointer.tile-click"
                data-lk-audio-muted={if muted { "true" } else { "false" }}
                data-lk-video-muted={if published { "false" } else { "true" }}
                data-lk-speaking={if participants().is_speaking(participant.user) { "true" } else { "false" }}
                data-lk-local-participant={if is_local { "true" } else { "false" }}
                data-lk-source={source.name()} data-lk-facing-mode="undefined"
                data-speaking={if shows_speaking { "true" } else { "false" }}
                data-video-muted={if video_muted { "true" } else { "false" }}
                data-source={source.name()} data-tile-presentation={presentation.name()}
                onContextMenu={open_menu.clone()} onClick={with!((activate) move |_: MouseEvent| activate.run())} onKeyDown={on_key_down}
                onLongPress={Callback::new(|()| {})} role="button" tabIndex={0}>
                {media}
                {(screen_state == ScreenShareState::Buffering).then(|| jsx! {
                    <ScreenShareBufferingFrame label={tr!("Stream buffering")} className={styles::screenShareBufferingFrame}
                        flx="voice.voice-participant-tile.voice-participant-tile-inner.screen-share-buffering-frame" />
                })}
                {is_camera_buffering.then(|| jsx! {
                    <ScreenShareBufferingFrame label={tr!("Camera loading")} className={styles::screenShareBufferingFrame}
                        flx="voice.voice-participant-tile.voice-participant-tile-inner.camera-buffering-frame" />
                })}
                {(screen_state == ScreenShareState::WatchFailed).then(|| jsx! {
                    <ScreenShareBufferingFrame label={format!("{failed_title} {failed_subtext}")}
                        failure={Some((failed_title.clone(), failed_subtext.clone()))} className={styles::screenShareBufferingFrame}
                        flx="voice.voice-participant-tile.voice-participant-tile-inner.screen-share-watch-failed-frame" />
                })}
                {(screen_state == ScreenShareState::WatchPrompt).then(|| jsx! {
                    <WatchStreamOverlay watchedStreams={watched_streams} onAddStream={add_click} onWatch={watch_click} />
                })}
                {(screen_state == ScreenShareState::StreamEnded).then(|| jsx! {
                    <div className={styles::streamEndedOverlay}
                        data-flx="voice.voice-participant-tile.voice-participant-tile-inner.stream-ended-overlay">
                        <div className={styles::streamEndedContent}
                            data-flx="voice.voice-participant-tile.voice-participant-tile-inner.stream-ended-content">
                            <span className={styles::streamEndedTitle}
                                data-flx="voice.voice-participant-tile.voice-participant-tile-inner.stream-ended-title">
                                {tr!("Stream ended")}
                            </span>
                            <Button variant={ButtonVariant::Secondary} compact={true} fitContent={true} onClick={end_click}
                                className={styles::streamEndedButton}
                                data-flx="voice.voice-participant-tile.voice-participant-tile-inner.stream-ended-button.stop-propagation">
                                {tr!("Stop watching")}
                            </Button>
                        </div>
                    </div>
                })}
                {(is_own_camera_hidden && !is_placeholder).then(|| jsx! {
                    <CameraHiddenOverlay onReveal={Callback::new(|e: MouseEvent| {
                        e.stop_propagation();
                        voice_settings().set(ViewSetting::ShowMyOwnCamera, true);
                    })} />
                })}
                {(is_own_screen_share && !is_placeholder && hides_own_screen).then(paused)}
                {shows_info.then(|| jsx! {
                    <div className={styles::streamInfoHud} data-flx="voice.voice-participant-tile.voice-participant-tile-inner.stream-info-hud">
                        {match track_info {
                            Some(info) => jsx! { <StreamInfoPill info={info} onTile={true} /> },
                            None => jsx! { <LiveBadge showTooltip={false} onVoiceTile={true} /> },
                        }}
                    </div>
                })}
                {(is_camera_disabled && !is_own_camera_hidden && !is_placeholder).then(|| jsx! {
                    <div className={styles::videoDisabledOverlay}
                        data-flx="voice.voice-participant-tile.voice-participant-tile-inner.video-disabled-overlay">
                        <VideoCameraSlashIcon weight={Weight::Fill} className={styles::videoDisabledIcon}
                            data-flx="voice.voice-participant-tile.voice-participant-tile-inner.video-disabled-icon" />
                    </div>
                })}
                {(show_focus_indicator && is_grid_tile && is_focused_on_this && !is_placeholder).then(|| jsx! {
                    <div className={styles::focusOverlay} data-flx="voice.voice-participant-tile.voice-participant-tile-inner.focus-overlay">
                        <EyeIcon weight={Weight::Fill} className={styles::focusOverlayIcon}
                            data-flx="voice.voice-participant-tile.voice-participant-tile-inner.focus-overlay-icon" />
                    </div>
                })}
                {(!is_placeholder).then(|| jsx! {
                    <TilePills group={group.clone().filter(|_| is_grid_tile)} viewers={if is_grid_tile { viewers.clone() } else { Vec::new() }}
                        guild={guild} channel={channel_id} />
                })}
                {(!hide_metadata).then(|| jsx! {
                    <TileMetadata name={name} shown={shown} isModeratorOrPermissionMuted={shown.guild_mute || permission_muted}
                        isCurrentUser={is_current_user} permissionMuted={permission_muted}
                        isMobile={voice_state.is_some_and(|state| state.is_mobile.or(false))}
                        onMenu={(is_grid_tile && !is_local && user.is_some()).then_some(open_menu)} />
                })}
            </LongPressable>
        </FocusRing>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_screen_says_what_it_waits_for() {
        let screen = ScreenShareSignals { is_remote_screen: true, is_published: true, ..Default::default() };
        let of = ScreenShareState::select;
        assert_eq!(of(ScreenShareSignals { is_published: true, ..Default::default() }), ScreenShareState::Idle);
        assert_eq!(of(screen), ScreenShareState::WatchPrompt);
        assert_eq!(of(ScreenShareSignals { is_focus_tile: true, ..screen }), ScreenShareState::Idle);
        let watched = ScreenShareSignals { is_watching: true, ..screen };
        assert_eq!(of(watched), ScreenShareState::Buffering);
        assert_eq!(of(ScreenShareSignals { has_rendered: true, ..watched }), ScreenShareState::Idle);
        assert_eq!(of(ScreenShareSignals { has_failed: true, ..watched }), ScreenShareState::WatchFailed);
        assert_eq!(of(ScreenShareSignals { is_published: false, ..watched }), ScreenShareState::StreamEnded);
    }
}
