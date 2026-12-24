// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/{ScreenShareBufferingFrame.tsx, FeedHiddenOverlay.tsx,
// GetPlaceholderAvatarColor.ts} and voice_participant_tile/{ScreenSharePlaceholder,FocusedCameraPlaceholder,WatchStreamOverlay}.tsx

use base::constants::media_proxy_asset_sizes::MEDIA_PROXY_AVATAR_SIZE_PROFILE;
use base::{tr, Id};
use css::{ScreenShareBufferingFrame as buffering, VoiceCallView as call_styles, VoiceParticipantTile as styles};
use icons::{MonitorPlayIcon, PlusIcon, VideoCameraIcon, Weight};
use shared::avatars::Avatar;
use shared::live_badge::LiveBadge;
use std::rc::Rc;
use ::state::theme::color_utils::int2hex;
use ::state::user::avatar_utils::get_default_avatar_primary_color;
use ::state::{GuildMember, User};
use ui::{Button, ButtonVariant};
use ui_base::theme::rem_from_px;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

const TILE_AVATAR_BASE: u32 = 192;
const DEFAULT_ACCENT_COLOR: &str = "#4641D9";

/// The colour behind somebody who shows no picture.
pub fn get_placeholder_avatar_color(user: Option<&User>, member: Option<&GuildMember>) -> Str {
    let Some(user) = user else { return DEFAULT_ACCENT_COLOR.into() };
    if let Some(color) = user.avatar_color {
        return int2hex(color);
    }
    if user.avatar.is_none() && member.is_none_or(|member| member.avatar.is_none()) {
        return int2hex(get_default_avatar_primary_color(user.id));
    }
    let accent = member.and_then(|member| member.accent_color).or(user.accent_color.cloned());
    accent.map_or(DEFAULT_ACCENT_COLOR.into(), int2hex)
}

#[component]
pub fn TileAvatar(user: Option<Rc<User>>, guild: Option<Id>, is_speaking: bool, dimmed: bool, animate: bool, flx: &'static str) -> Node {
    let Some(user) = user else { return Node::Empty };
    let ring = if is_speaking { styles::avatarRingSpeaking } else { styles::avatarRing };
    jsx! {
        <div className={cx![styles::tileAvatarRing, ring, dimmed.then_some(styles::focusedPlaceholderAvatarDimmed)]}
            data-flx={format!("{flx}.avatar-ring")}>
            <Avatar user={user} size={TILE_AVATAR_BASE} mediaSize={MEDIA_PROXY_AVATAR_SIZE_PROFILE} forceAnimate={animate}
                className={styles::avatarFlexShrink} guildId={guild}
                style={style! { "width" => "var(--tile-avatar-size)", "height" => "var(--tile-avatar-size)" }}
                data-flx={format!("{flx}.avatar-flex-shrink")} />
        </div>
    }
}

/// Stands where the picture would be: a screen, or in the small row the camera of whom the large picture shows.
#[component]
pub fn DimmedPlaceholder(user: Option<Rc<User>>, guild: Option<Id>, is_screen: bool, show_live_badge: bool, background: Str) -> Node {
    let flx = if is_screen {
        "voice.voice-participant-tile.screen-share-placeholder"
    } else {
        "voice.voice-participant-tile.focused-camera-placeholder"
    };
    let at = |part: &str| Str::from(format!("{flx}.{part}"));
    let surface = if is_screen { styles::focusedPlaceholderScreenSurface } else { call_styles::lkParticipantPlaceholder };
    let icon = if is_screen {
        jsx! { <MonitorPlayIcon weight={Weight::Bold} className={styles::focusedPlaceholderIcon} data-flx={at("focused-placeholder-icon")} /> }
    } else {
        jsx! { <VideoCameraIcon weight={Weight::Fill} className={styles::focusedPlaceholderIcon} data-flx={at("focused-placeholder-icon")} /> }
    };
    jsx! {
        <div style={style! { "background-color" => background, "opacity" => 1 }} className={surface}
            data-flx={at(if is_screen { "focused-placeholder-screen-surface" } else { "div" })}>
            <TileAvatar user={user} guild={guild} dimmed={true} flx={flx} />
        </div>
        <div className={styles::focusedPlaceholderCameraOverlay} data-flx={at("focused-placeholder-camera-overlay")} />
        <div className={styles::focusedPlaceholderIconLayer} data-flx={at("focused-placeholder-icon-layer")}>{icon}</div>
        {show_live_badge.then(|| jsx! {
            <div className={styles::focusedPlaceholderLiveBadge} data-flx={at("focused-placeholder-live-badge")}>
                <LiveBadge showTooltip={false} onVoiceTile={true} />
            </div>
        })}
    }
}

/// `failure`: the title and the line under it, in place of the turning dots.
#[component]
pub fn ScreenShareBufferingFrame(label: Str, in_corner: bool, failure: Option<(Str, Str)>, class_name: Option<Str>, flx: &'static str) -> Node {
    let at = |part: &str| Str::from(format!("{flx}.{part}"));
    let dots = [
        buffering::dot0, buffering::dot1, buffering::dot2, buffering::dot3, buffering::dot4, buffering::dot5, buffering::dot6,
        buffering::dot7, buffering::dot8,
    ];
    let content = match &failure {
        Some((title, subtext)) => jsx! {
            <div className={buffering::failureContent} data-flx={at("failure-content")}>
                <span className={buffering::failureTitle} data-flx={at("failure-title")}>{title}</span>
                {(!subtext.is_empty()).then(|| jsx! {
                    <span className={buffering::failureSubtext} data-flx={at("failure-subtext")}>{subtext}</span>
                })}
            </div>
        },
        None => jsx! {
            <div className={buffering::spinner} aria-hidden="true" data-flx={at("spinner")}>
                {dots.iter().enumerate().map(|(index, dot)| jsx! {
                    <span key={index} className={cx![buffering::dot, *dot]} data-flx={at(&format!("dot-{index}"))} />
                }).collect::<Vec<_>>()}
            </div>
        },
    };
    jsx! {
        <div className={cx![buffering::root, in_corner.then_some(buffering::corner), class_name]}
            role={if failure.is_some() { "alert" } else { "status" }} data-flx={flx}>
            <span className={buffering::srOnly} data-flx={at("label")}>{label}</span>
            {content}
        </div>
    }
}

/// `VoiceSettings.showMyOwnCamera` is off.
#[component]
pub fn CameraHiddenOverlay(on_reveal: Callback<MouseEvent>) -> Node {
    use css::FeedHiddenOverlay as hidden;
    jsx! {
        <div className={hidden::feedHiddenOverlay} data-flx="voice.feed-hidden-overlay.feed-hidden-overlay">
            <span className={hidden::feedHiddenText} data-flx="voice.feed-hidden-overlay.feed-hidden-text">{tr!("Camera hidden")}</span>
            <Button variant={ButtonVariant::Secondary} fitContent={true} onClick={on_reveal} className={hidden::feedHiddenButton}
                leftIcon={jsx! {
                    <MonitorPlayIcon size={rem_from_px(18)} weight={Weight::Bold} data-flx="voice.feed-hidden-overlay.monitor-play-icon" />
                }}
                data-flx="voice.feed-hidden-overlay.feed-hidden-button.reveal">
                {tr!("Show camera")}
            </Button>
        </div>
    }
}

/// `watched_streams`: how many are watched already.
#[component]
pub fn WatchStreamOverlay(watched_streams: usize, on_add_stream: Callback<MouseEvent>, on_watch: Callback<MouseEvent>) -> Node {
    let add = move || {
        let tooltip = tr!(
            "{count, plural, one {Keep watching # stream and add this one} other {Keep watching # streams and add this one}}",
            count = watched_streams
        );
        jsx! {
            <Tooltip text={tooltip}>
                <Button variant={ButtonVariant::Secondary} fitContent={true} onClick={on_add_stream.clone()}
                    className={cx![styles::watchStreamButton, styles::watchStreamSecondaryButton]} aria-label={tr!("Add stream")}
                    leftIcon={jsx! {
                        <PlusIcon weight={Weight::Bold} size={rem_from_px(18)} data-flx="voice.voice-participant-tile.watch-stream-overlay.plus-icon" />
                    }}
                    data-flx="voice.voice-participant-tile.watch-stream-overlay.watch-stream-button.add-stream">
                    <span className={styles::watchStreamButtonLabel} data-flx="voice.voice-participant-tile.watch-stream-overlay.add-label">
                        {tr!("Add stream")}
                    </span>
                </Button>
            </Tooltip>
        }
    };
    jsx! {
        <div className={styles::watchStreamOverlay} data-flx="voice.voice-participant-tile.watch-stream-overlay.watch-stream-overlay">
            <div className={styles::watchStreamButtons} data-flx="voice.voice-participant-tile.watch-stream-overlay.watch-stream-buttons">
                <Button variant={ButtonVariant::Primary} fitContent={true} onClick={on_watch}
                    className={cx![styles::watchStreamButton, styles::watchStreamPrimaryButton]} aria-label={tr!("Watch stream")}
                    leftIcon={jsx! {
                        <MonitorPlayIcon size={rem_from_px(18)} weight={Weight::Bold}
                            data-flx="voice.voice-participant-tile.watch-stream-overlay.monitor-play-icon" />
                    }}
                    data-flx="voice.voice-participant-tile.watch-stream-overlay.watch-stream-button">
                    <span className={styles::watchStreamButtonLabel} data-flx="voice.voice-participant-tile.watch-stream-overlay.watch-label">
                        {tr!("Watch stream")}
                    </span>
                </Button>
                {(watched_streams > 0).then(add)}
            </div>
        </div>
    }
}
