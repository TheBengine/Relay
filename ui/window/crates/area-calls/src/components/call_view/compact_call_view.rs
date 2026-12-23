// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/{CompactVoiceCallView.tsx, compact_voice_call_view/CompactVoiceCallViewInner.tsx,
// compact_voice_call_view/CompactVoiceCallPlaceholderView.tsx, compact_voice_call_view/useConnectionLabel.ts,
// compact_voice_call_view/CompactVoiceCallPresentationStateMachine.ts} and
// channel/components/channel_view/ChannelCompactCallSurface.tsx

use super::compact_metrics::{avatar_layout, rounded_px};
use super::compact_resize::{use_compact_resize, ResizeHandle};
use super::control_bar::VoiceControlBar;
use super::corner::{use_voice_call_corner_lift, VoiceCallCornerControls};
use super::fullscreen::use_voice_call_app_fullscreen;
use super::height_toggle_button::CompactCallHeightToggleButton;
use super::hud::{call_surface, use_expanded_users, use_hud};
use super::layout_content::VoiceCallLayoutContent;
use super::tracks::use_voice_call_tracks_and_layout;
use crate::components::voice_participant_avatar_entries::use_voice_participant_avatar_entries;
use crate::components::voice_participant_wrapped_avatar_list::VoiceParticipantWrappedAvatarList;
use crate::engine::connection::connection;
use crate::state::compact_voice_call_height::{get_compact_voice_call_expansion_key, COMPACT_VOICE_CALL_HEIGHT_MIN};
use crate::state::voice_call_layout::LayoutMode;
use base::tr;
use css::{ChannelIndexPage as page_styles, CompactVoiceCallView as styles, VoiceCallView as call_styles};
use std::rc::Rc;
use ::state::slots::CompactCallSurface;
use ::state::{call_state, Channel};
use ui_base::state::keyboard_mode;
use view::prelude::*;

/// The part of a channel's page that shows its call.
pub fn channel_compact_call_surface(surface: CompactCallSurface) -> Node {
    let CompactCallSurface { channel, expanded, unread_count, live, fallback, reserve_header_chrome, on_toggle_expanded, on_fullscreen } = surface;
    let class_name = cx![page_styles::compactVoiceCallView, expanded.then_some(page_styles::compactVoiceCallViewExpanded)];
    let view = if live {
        jsx! {
            <CompactVoiceCallView key="live" channel={channel} className={class_name} fillHeight={expanded} unreadCount={unread_count}
                avatarFallback={Some(fallback).filter(|fallback| !matches!(fallback, Node::Empty))} reserveHeaderChrome={reserve_header_chrome}
                onToggleExpanded={on_toggle_expanded} onFullscreen={on_fullscreen} />
        }
    } else {
        jsx! {
            <CompactVoiceCallPlaceholder key="placeholder" channel={channel} className={class_name} fillHeight={expanded}
                unreadCount={unread_count} avatarFallback={fallback} onToggleExpanded={on_toggle_expanded} />
        }
    };
    jsx! {
        <div className={cx![page_styles::compactCallWrapper, expanded.then_some(page_styles::compactCallWrapperExpanded)]}
            data-flx="channel.channel-view.channel-compact-call-surface.compact-call-wrapper">{view}</div>
    }
}

/// Before joining.
#[component]
pub fn CompactVoiceCallPlaceholder(
    channel: Rc<Channel>,
    class_name: Str,
    fill_height: bool,
    unread_count: u32,
    avatar_fallback: Node,
    on_toggle_expanded: Callback,
) -> Node {
    let container = use_ref(|| None::<HtmlElement>);
    let key: Str = channel.id.to_string().into();
    let resize = use_compact_resize(container, &key, !fill_height);
    let view_id: Str = format!("compact-call-view-{key}").into();
    let around = avatar_layout(resize.height.unwrap_or(0.0), None);
    let height = resize.height;
    let container_style = style! {
        "--compact-call-participant-count" => "0",
        "height" => height.map(px),
        "min-height" => height.map(|_| px(COMPACT_VOICE_CALL_HEIGHT_MIN)),
        "max-height" => height.map(|_| px(resize.max_height)),
        "--compact-call-height" => height.map(rounded_px),
        "--compact-call-audio-avatar-padding-top" => rounded_px(around.top),
        "--compact-call-audio-avatar-padding-bottom" => rounded_px(around.bottom),
        "--compact-call-edge-gradient-extension" => rounded_px(around.gradient_extension),
    };
    jsx! {
        <section id={&view_id} ref={container} data-voice-call-root="true"
            className={cx![
                styles::container, call_styles::voiceRoot, class_name, styles::containerNoControlBar,
                fill_height.then_some(styles::containerFillHeight), resize.is_resizing.then_some(styles::containerResizing),
                call_styles::forceHudVisible, keyboard_mode().enabled().then_some(call_styles::keyboardModeActive),
            ]}
            aria-label={tr!("Voice call. {statusText}.", statusText = tr!("Disconnected"))} style={container_style}
            data-flx="voice.compact-voice-call-view.compact-voice-call-placeholder-view.container">
            <div className={cx![styles::contentArea, styles::contentAreaAudioOnly]} data-audio-only="true"
                data-flx="voice.compact-voice-call-view.compact-voice-call-placeholder-view.content-area">
                <div className={cx![styles::audioAvatarLayout, styles::audioAvatarLayoutFullBleed]}
                    data-flx="voice.compact-voice-call-view.compact-voice-call-placeholder-view.audio-avatar-layout">
                    <div className={cx![styles::audioAvatarLayoutInner, styles::audioAvatarLayoutInnerFullBleed]}
                        data-flx="voice.compact-voice-call-view.compact-voice-call-placeholder-view.audio-avatar-layout-inner">
                        {avatar_fallback}
                    </div>
                </div>
            </div>
            <CompactCallHeightToggleButton isChatHidden={fill_height} unreadCount={unread_count} callViewId={&view_id}
                onToggle={on_toggle_expanded} />
            {(!fill_height).then(|| jsx! {
                <ResizeHandle resize={resize}
                    flx="voice.compact-voice-call-view.compact-voice-call-placeholder-view.resize-handle.resize-key-down"
                    pillFlx="voice.compact-voice-call-view.compact-voice-call-placeholder-view.resize-pill" />
            })}
        </section>
    }
}

/// `useConnectionLabel`; the flag says that the call goes on.
fn connection_label(participant_count: usize) -> (Str, bool) {
    let call = connection().state();
    if call.reconnecting {
        (tr!("Reconnecting…"), false)
    } else if call.connected {
        (tr!("{count, plural, one {In call} other {# in call}}", count = participant_count), true)
    } else if call.connecting {
        (tr!("Connecting…"), false)
    } else {
        (tr!("Disconnected"), false)
    }
}

/// Width, height, height of the content, height of the bar.
type Measured = (f64, f64, f64, f64);

/// The call this window is in, beside the chat or in its place.
#[component]
pub fn CompactVoiceCallView(
    channel: Rc<Channel>,
    class_name: Str,
    fill_height: bool,
    reserve_header_chrome: bool,
    unread_count: u32,
    /// In place of the big avatars.
    avatar_fallback: Option<Node>,
    on_toggle_expanded: Callback,
    on_fullscreen: Option<Callback>,
) -> Node {
    let container = use_ref(|| None::<HtmlElement>);
    let content = use_ref(|| None::<HtmlElement>);
    let bar = use_ref(|| None::<HtmlElement>);
    let fullscreen = use_voice_call_app_fullscreen(container);
    let corner_lift = use_voice_call_corner_lift(container);
    let (expanded_users, toggle_expanded_user) = use_expanded_users();
    let tracks = Rc::new(use_voice_call_tracks_and_layout(&channel, &expanded_users));
    let message = call_state().get_call(channel.id).and_then(|call| call.message_id);
    let height_key = get_compact_voice_call_expansion_key(channel.id, message);
    let resize = use_compact_resize(container, &height_key, !fill_height);
    let view_id: Str = format!("compact-call-view-{height_key}").into();
    let entries = use_voice_participant_avatar_entries(channel.guild_id, Some(channel.id));
    let has_media = !tracks.screens.is_empty() || tracks.cameras_all.iter().any(|track| track.published);
    let shows_layout = has_media || fill_height;
    let hud = use_hud(container, false, resize.is_resizing);
    let (status, is_going_on) = connection_label(tracks.participant_count);
    let label = if is_going_on { tr!("Voice call. {statusText}.", statusText = status) } else { status };

    let measured = use_state(|| None::<Measured>);
    let measure = move || {
        let (Some(container), Some(content)) = (container.get(), content.get()) else { return };
        let (all, inner) = (container.get_bounding_client_rect(), content.get_bounding_client_rect());
        let bar = bar.get().map_or(0.0, |bar| bar.get_bounding_client_rect().height());
        let next = (all.width(), all.height(), inner.height(), bar);
        let has_changed = rx::untracked(|| measured.get()).is_none_or(|before| {
            [(before.0, next.0), (before.1, next.1), (before.2, next.2), (before.3, next.3)].iter().any(|(a, b)| (a - b).abs() >= 0.5)
        });
        if has_changed {
            measured.set(Some(next));
        }
    };
    use_layout_effect((resize.height, fill_height, height_key.clone(), shows_layout), move || measure());
    use_layout_effect((), move || {
        let targets: Vec<web::Element> = [container.get(), content.get(), bar.get()].into_iter().flatten().map(Into::into).collect();
        ResizeWatch::new(&targets.iter().collect::<Vec<_>>(), move |_| measure())
    });
    let (width, height, content_height, bar_height) = measured.get().unwrap_or_default();
    let bar_height = bar_height + corner_lift;
    let call_height = resize.height.unwrap_or(height);
    let around = avatar_layout(call_height, Some(bar_height));
    let positive = |value: f64| (value > 0.0).then(|| rounded_px(value));
    let chosen = resize.height;
    let container_style = style! {
        "--compact-call-participant-count" => tracks.participant_count.to_string(),
        "--voice-call-corner-lift" => format!("{corner_lift}px"),
        "--compact-call-width" => positive(width),
        "--compact-call-height" => positive(call_height),
        "--compact-call-content-height" => positive(content_height),
        "--compact-call-control-height" => positive(bar_height),
        "--compact-call-audio-avatar-padding-top" => rounded_px(around.top),
        "--compact-call-audio-avatar-padding-bottom" => rounded_px(around.bottom),
        "--compact-call-edge-gradient-extension" => rounded_px(around.gradient_extension),
        "height" => chosen.map(px),
        "min-height" => chosen.map(|_| px(COMPACT_VOICE_CALL_HEIGHT_MIN)),
        "max-height" => chosen.map(|_| px(resize.max_height)),
    };
    let is_full = fullscreen.is_fullscreen;
    let toggle_fullscreen = Callback::new(with!((fullscreen, on_fullscreen) move |()| match &on_fullscreen {
        Some(on_fullscreen) if !is_full => on_fullscreen.run(),
        _ => fullscreen.toggle.run(),
    }));
    let body = if shows_layout {
        let is_full_height = fill_height;
        jsx! {
            <div className={cx![
                    styles::layoutHost, is_full_height.then_some(styles::layoutHostFullHeight),
                    (is_full_height && tracks.layout_mode == LayoutMode::Grid).then_some(styles::layoutHostFullHeightGrid),
                    (is_full_height && tracks.layout_mode == LayoutMode::Focus).then_some(styles::layoutHostFullHeightFocus),
                ]}
                data-flx="voice.compact-voice-call-view.layout-node.layout-host">
                <VoiceCallLayoutContent channel={channel.clone()} tracks={tracks.clone()} compact={!is_full_height} isAppFullscreen={is_full}
                    onExpandUser={toggle_expanded_user} />
            </div>
        }
    } else {
        let avatars = avatar_fallback.unwrap_or_else(|| jsx! {
            <VoiceParticipantWrappedAvatarList entries={entries} guild={channel.guild_id} channel={Some(channel.id)}
                className={styles::audioAvatarList} />
        });
        jsx! {
            <div className={styles::audioAvatarLayout} data-flx="voice.compact-voice-call-view.avatar-fallback-node.audio-avatar-layout">
                <div className={styles::audioAvatarLayoutInner}
                    data-flx="voice.compact-voice-call-view.avatar-fallback-node.audio-avatar-layout-inner">{avatars}</div>
            </div>
        }
    };
    let surface = call_surface();
    jsx! {
        <section id={&view_id} ref={container} data-voice-call-root="true"
            className={cx![
                styles::container, call_styles::voiceRoot, class_name,
                reserve_header_chrome.then_some(styles::containerReserveHeaderChrome),
                fill_height.then_some(styles::containerFillHeight), resize.is_resizing.then_some(styles::containerResizing),
                resize.is_resizing.then_some(call_styles::interactionActive), (!shows_layout).then_some(call_styles::forceHudVisible),
                hud.is_pointer_active.then_some(call_styles::pointerActive), hud.is_pinned.then_some(call_styles::contextMenuActive),
                keyboard_mode().enabled().then_some(call_styles::keyboardModeActive), is_full.then_some(call_styles::voiceCallFullscreen),
            ]}
            aria-label={label} style={container_style} data-voice-call-avatar-mode={(!shows_layout).then_some("true")}
            onPointerEnter={hud.on_activity.clone()} onPointerMove={hud.on_activity.clone()} onPointerDown={hud.on_activity}
            onPointerLeave={hud.on_leave}
            data-flx="voice.compact-voice-call-view.compact-voice-call-view-inner.section.voice-root-pointer-activity">
            <div ref={content} className={cx![styles::contentArea, surface.clone(), (!shows_layout).then_some(styles::contentAreaAudioOnly)]}
                data-audio-only={(!shows_layout).then_some("true")}
                data-flx="voice.compact-voice-call-view.compact-voice-call-view-inner.content-area">{body}</div>
            <footer ref={bar}
                className={cx![styles::controlBarSection, surface.clone(), call_styles::voiceChrome, call_styles::voiceEdgeFadeBottom]}
                data-flx="voice.compact-voice-call-view.compact-voice-call-view-inner.control-bar-section">
                <div className={styles::controlBarInner}
                    data-flx="voice.compact-voice-call-view.compact-voice-call-view-inner.control-bar-inner"><VoiceControlBar /></div>
            </footer>
            <CompactCallHeightToggleButton isChatHidden={fill_height} unreadCount={unread_count} callViewId={&view_id}
                onToggle={on_toggle_expanded} />
            <VoiceCallCornerControls wrapClassName={cx![styles::fullscreenButtonWrap, surface, call_styles::voiceChrome]}
                showsFullscreen={fullscreen.is_supported} isFullscreen={is_full} onToggleFullscreen={toggle_fullscreen} />
            {(!fill_height).then(|| jsx! {
                <ResizeHandle resize={resize}
                    flx="voice.compact-voice-call-view.compact-voice-call-view-inner.resize-handle.resize-key-down"
                    pillFlx="voice.compact-voice-call-view.compact-voice-call-view-inner.resize-pill" />
            })}
        </section>
    }
}
