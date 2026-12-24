// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/VoiceCallView.tsx, without stages, phones and windows of their own

use super::control_bar::VoiceControlBar;
use super::corner::{use_voice_call_corner_lift, VoiceCallCornerControls};
use super::fullscreen::{use_voice_call_app_fullscreen, use_voice_call_fullscreen_portal_host, CallFullscreen};
use super::grid_metrics::packed_layout;
use super::hud::{call_surface, use_expanded_users, use_hud};
use super::layout_content::VoiceCallLayoutContent;
use super::stream_header_info::of_track;
use super::tracks::{use_voice_call_tracks_and_layout, CallTracks};
use crate::components::voice_details_popout::VoiceDetailsPopout;
use crate::components::voice_participant_avatar_entries::use_voice_participant_avatar_entries;
use crate::components::voice_participant_wrapped_avatar_list::VoiceParticipantWrappedAvatarList;
use crate::engine::connection::{connection, Place};
use crate::relay::participants::VideoSource;
use crate::state::voice_call_layout::LayoutMode;
use base::{tr, Id};
use css::{ChannelHeader as header_styles, VoiceCallView as styles};
use icons::{ChartBarIcon, ListIcon, StarIcon, Weight};
use shared::{ChannelHeaderIcon, InboxButton, NativeDragRegion};
use std::rc::Rc;
use ::state::slots::{self, ChannelIcon};
use ::state::{favorites, Channel};
use ui::commands::toast_commands;
use ui_base::accessibility::accessibility;
use ui_base::floating::Placement;
use ui_base::focus_ring::FocusRing;
use ui_base::overlay::portal_host::PORTAL_HOST;
use ui_base::popover::{use_popout, Popout, PopoutRender};
use ui_base::state::{keyboard_mode, popouts};
use view::prelude::*;

const VOICE_CALL_STATS_POPOUT_ID: &str = "voice-call-view-stats-popout";

/// Goes to the full screen once for every wish.
fn use_fullscreen_request(fullscreen: &CallFullscreen, request: u32) {
    let enter = fullscreen.enter.clone();
    use_effect(request, move || enter.run());
}

fn header_start(channel: &Channel, on_close: Callback) -> Node {
    jsx! {
        <div className={header_styles::headerLeftSection} data-flx="voice.voice-call-view.voice-call-view-inner.div">
            <FocusRing offset={-2}>
                <button type="button" className={cx![header_styles::backButtonDesktop, styles::voiceHeaderBackButton]}
                    onClick={move |_: MouseEvent| on_close.run()} aria-label={tr!("Back to voice channel")}
                    data-flx="voice.voice-call-view.voice-call-view-inner.button.back-click--2">
                    <ListIcon weight={Weight::Bold} className={header_styles::backIcon}
                        data-flx="voice.voice-call-view.voice-call-view-inner.list-icon" />
                </button>
            </FocusRing>
            <div className={header_styles::leftContentContainer} data-flx="voice.voice-call-view.voice-call-view-inner.div--2">
                <div className={header_styles::channelInfoContainer} data-flx="voice.voice-call-view.voice-call-view-inner.div--3">
                    {slots::CHANNEL_ICON.call(ChannelIcon {
                        size: None,
                        channel: Some(channel.id),
                        kind: channel.kind,
                        class_name: header_styles::channelIcon.into(),
                        data_flx: "voice.voice-call-view.voice-call-view-inner.channel-icon".into(),
                    })}
                    <span className={header_styles::channelName} data-flx="voice.voice-call-view.voice-call-view-inner.span">
                        {channel.name.clone().unwrap_or_default()}
                    </span>
                </div>
            </div>
        </div>
    }
}

#[component]
fn FavoriteButton(channel: Rc<Channel>) -> Node {
    let is_favorited = favorites().get_channel(channel.id).is_some();
    if !accessibility().show_favorites() {
        return Node::Empty;
    }
    let toggle = move |_: MouseEvent| {
        if is_favorited {
            favorites().remove_channel(channel.id);
            toast_commands::brief_success(tr!("Channel removed from favourites"));
        } else {
            favorites().add_channel(channel.id, channel.guild_id.unwrap_or(Id::ME), None);
            toast_commands::brief_success(tr!("Channel added to favourites"));
        }
    };
    jsx! {
        <ChannelHeaderIcon icon={StarIcon::ICON} iconWeight={if is_favorited { Weight::Fill } else { Weight::Bold }}
            label={if is_favorited { tr!("Remove from favourites") } else { tr!("Add to favourites") }}
            className={styles::voiceHeaderIconButton} isSelected={is_favorited} onClick={toggle}
            data-flx="voice.voice-call-view.voice-call-view-inner.channel-header-icon.toggle-favorite" />
    }
}

/// What is wrong with the connection, if anything.
fn connection_state() -> Node {
    let call = connection().state();
    let (text, class_name) = if call.reconnecting {
        (tr!("Reconnecting…"), styles::statusReconnecting)
    } else if call.connected {
        return Node::Empty;
    } else if call.connecting {
        (tr!("Connecting…"), styles::statusConnecting)
    } else {
        (tr!("Disconnected"), styles::statusDisconnected)
    };
    jsx! {
        <div className={cx![styles::connectionStatusContainer, class_name]}
            data-flx="voice.voice-call-view.voice-call-view-inner.connection-status-container">
            <div className={styles::connectionStatusDot} data-flx="voice.voice-call-view.voice-call-view-inner.connection-status-dot" />
            {text}
        </div>
    }
}

/// The grid gives way to one large picture while not all tiles fit; answers whether it does.
fn use_grid_overflow(container: Ref<Option<HtmlElement>>, is_grid: bool, tile_count: usize) -> (bool, Callback<usize>) {
    /// What the page takes around the tiles.
    type Inset = (i32, i32);
    let inset = use_state(|| None::<Inset>);
    let on_hidden_count = use_callback((), move |hidden: usize| {
        let grid = container.get().filter(|_| hidden > 0).and_then(|container| {
            let viewport = container.query_selector(&format!(".{}", css::VoiceGridLayout::gridViewport)).ok().flatten()?;
            Some((container.client_width() - viewport.client_width(), container.client_height() - viewport.client_height()))
        });
        inset.set(grid);
    });
    use_effect(is_grid, move || {
        if !is_grid {
            inset.set(None);
        }
    });
    let around = inset.get();
    use_effect((around, tile_count), move || {
        let (container, (width, height)) = (container.get()?, around?);
        let element: web::Element = container.clone().into();
        let release = move || {
            let size = (f64::from(container.client_width() - width), f64::from(container.client_height() - height));
            if packed_layout(tile_count, size, false).visible_tile_count >= tile_count {
                inset.set(None);
            }
        };
        release();
        Some(ResizeWatch::new(&[&element], move |_| release()))
    });
    (is_grid && around.is_some(), on_hidden_count)
}

#[component]
fn VoiceCallViewInner(channel: Rc<Channel>, fullscreen_request: u32, on_close: Callback) -> Node {
    let container = use_ref(|| None::<HtmlElement>);
    let portal_host = use_state(|| None::<HtmlElement>);
    let set_portal_host = use_callback((), move |host: Option<web::Element>| {
        portal_host.set(host.and_then(|host| host.dyn_into().ok()));
    });
    let fullscreen = use_voice_call_app_fullscreen(container);
    use_fullscreen_request(&fullscreen, fullscreen_request);
    let is_full = fullscreen.is_fullscreen;
    let host = portal_host.get().filter(|_| is_full);
    use_voice_call_fullscreen_portal_host(is_full, host.clone());
    let inherited = use_context(&PORTAL_HOST);
    let corner_lift = use_voice_call_corner_lift(container);
    let (expanded_users, toggle_expanded_user) = use_expanded_users();
    let tracks = use_voice_call_tracks_and_layout(&channel, &expanded_users);
    let entries = use_voice_participant_avatar_entries(channel.guild_id, Some(channel.id));
    let is_stats_open = use_popout(VOICE_CALL_STATS_POPOUT_ID);
    let is_spectators_open = use_state(|| false);
    let hud = use_hud(container, popouts().is_open("inbox") || is_stats_open || is_spectators_open.get(), false);
    let has_tiles = tracks.has_screen_share || !tracks.cameras_shown.is_empty();
    let is_grid = tracks.layout_mode == LayoutMode::Grid;
    let (is_overflowing, on_hidden_count) = use_grid_overflow(container, is_grid, tracks.grid_entries.len());
    let is_focus = !is_grid || is_overflowing;
    let count = tracks.participant_count;
    let shown = Rc::new(CallTracks { layout_mode: if is_focus { LayoutMode::Focus } else { LayoutMode::Grid }, ..tracks });
    let focused_screen = shown.focus_main.as_ref().filter(|track| is_focus && track.source == VideoSource::ScreenShare);
    let stream_info = focused_screen.map(|track| {
        let info = of_track(&channel, track, Callback::new(move |open: bool| is_spectators_open.set(open)));
        jsx! {
            <div className={header_styles::voiceCallHeaderSupplement}
                data-flx="voice.voice-call-view.voice-call-view-inner.stream-focus-header-info-wrapper">{info}</div>
        }
    });
    let surface = call_surface();
    let main = if has_tiles {
        jsx! {
            <VoiceCallLayoutContent channel={channel.clone()} tracks={shown} isAppFullscreen={is_full} onHiddenCount={Some(on_hidden_count)}
                onExpandUser={toggle_expanded_user} />
        }
    } else {
        jsx! {
            <div className={styles::audioAvatarFallback} data-flx="voice.voice-call-view.voice-call-view-inner.audio-avatar-fallback">
                <VoiceParticipantWrappedAvatarList entries={entries} guild={channel.guild_id} channel={Some(channel.id)}
                    className={styles::audioAvatarFallbackList} />
            </div>
        }
    };
    let content = jsx! {
        <div ref={container} data-voice-call-root="true"
            className={cx![
                styles::root, styles::voiceRoot, is_focus.then_some(styles::rootFocused), is_full.then_some(styles::voiceCallFullscreen),
                hud.is_pointer_active.then_some(styles::pointerActive), hud.is_pinned.then_some(styles::contextMenuActive),
                keyboard_mode().enabled().then_some(styles::keyboardModeActive),
            ]}
            style={style! { "--voice-call-corner-lift" => format!("{corner_lift}px") }}
            onPointerEnter={hud.on_activity.clone()} onPointerMove={hud.on_activity.clone()} onPointerDown={hud.on_activity}
            onPointerLeave={hud.on_leave} data-flx="voice.voice-call-view.voice-call-view-inner.root">
            <output className={styles::srOnly} aria-live="polite" aria-atomic="true"
                data-flx="voice.voice-call-view.voice-call-view-inner.sr-only">
                {tr!("{count, plural, one {# participant in call} other {# participants in call}}", count = count)}
            </output>
            <NativeDragRegion className={cx![header_styles::headerContainer, styles::voiceChrome, styles::voiceHeader, styles::voiceEdgeFadeTop]}>
                {header_start(&channel, on_close)}
                <div className={header_styles::headerRightSection} data-flx="voice.voice-call-view.voice-call-view-inner.div--4">
                    {stream_info}
                    <FavoriteButton channel={channel.clone()} />
                    {connection_state()}
                    <Popout uniqueId={VOICE_CALL_STATS_POPOUT_ID} position={Placement::BOTTOM_END} offsetMainAxis={8.0}
                        render={|popout: PopoutRender| jsx! { <VoiceDetailsPopout onClose={popout.on_close} /> }}>
                        <ChannelHeaderIcon icon={ChartBarIcon::ICON} label={tr!("Connection stats")} className={styles::voiceHeaderIconButton}
                            isSelected={is_stats_open}
                            data-flx="voice.voice-call-view.voice-call-view-inner.channel-header-icon.stats-desktop" />
                    </Popout>
                    <InboxButton className={styles::voiceHeaderIconButton} data-flx="voice.voice-call-view.voice-call-view-inner.inbox-button" />
                </div>
            </NativeDragRegion>
            <div className={cx![
                    styles::mainContent, surface.clone(), (!is_focus).then_some(styles::mainContentGrid),
                    is_focus.then_some(styles::mainContentFocusFullscreen),
                ]}
                data-flx="voice.voice-call-view.voice-call-view-inner.div--5">{main}</div>
            <div className={cx![styles::controlBarContainer, surface.clone(), styles::voiceChrome, styles::voiceEdgeFadeBottom]}
                data-flx="voice.voice-call-view.voice-call-view-inner.control-bar-container"><VoiceControlBar /></div>
            <VoiceCallCornerControls wrapClassName={cx![styles::fullscreenButtonWrap, surface, styles::voiceChrome]}
                buttonClassName={styles::voiceHeaderIconButton} showsFullscreen={fullscreen.is_supported} isFullscreen={is_full}
                onToggleFullscreen={fullscreen.toggle} />
            <div ref={set_portal_host} data-voice-call-portal-host="true" data-flx="voice.voice-call-view.voice-call-view-inner.portal-host" />
        </div>
    };
    PORTAL_HOST.provide(host.map(Some).or(inherited), content)
}

/// While the call is not there yet.
#[component]
fn VoiceCallPendingView(channel: Rc<Channel>, fullscreen_request: u32, on_close: Callback) -> Node {
    let container = use_ref(|| None::<HtmlElement>);
    let fullscreen = use_voice_call_app_fullscreen(container);
    use_fullscreen_request(&fullscreen, fullscreen_request);
    jsx! {
        <div ref={container} data-voice-call-root="true"
            className={cx![
                styles::root, styles::voiceRoot, styles::forceHudVisible, fullscreen.is_fullscreen.then_some(styles::voiceCallFullscreen),
            ]}
            aria-busy="true" data-flx="voice.voice-call-view.pending.root">
            <NativeDragRegion className={cx![header_styles::headerContainer, styles::voiceChrome, styles::voiceHeader]}>
                {header_start(&channel, on_close)}
            </NativeDragRegion>
            <div className={styles::voiceCallPendingMain} data-flx="voice.voice-call-view.pending.main" />
            <div className={cx![styles::controlBarContainer, styles::voiceChrome]} data-flx="voice.voice-call-view.pending.footer" />
            <VoiceCallCornerControls wrapClassName={cx![styles::fullscreenButtonWrap, styles::voiceChrome]}
                buttonClassName={styles::voiceHeaderIconButton} showsFullscreen={fullscreen.is_supported}
                isFullscreen={fullscreen.is_fullscreen} onToggleFullscreen={fullscreen.toggle} />
        </div>
    }
}

/// The call over the whole page of its channel.
#[component]
pub fn VoiceCallView(channel: Rc<Channel>, fullscreen_request: u32, on_close: Callback) -> Node {
    let call = connection().state();
    if call.connected && call.place() == Some(Place { guild: channel.guild_id, channel: channel.id }) {
        jsx! { <VoiceCallViewInner key="call" channel={channel} fullscreenRequest={fullscreen_request} onClose={on_close} /> }
    } else {
        jsx! { <VoiceCallPendingView key="pending" channel={channel} fullscreenRequest={fullscreen_request} onClose={on_close} /> }
    }
}
