// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/{PiPOverlay.tsx, pip_overlay/PiPOverlayInner.tsx, pip_overlay/useFindTrackRef.ts}

mod geometry;
mod pane;
mod parts;

use self::pane::{opposite_corner, use_pane};
use self::parts::{PiPFooter, PiPHeader, PiPOverlayContextMenu};
use crate::components::call_view::tile::{TilePresentation, VoiceParticipantTile};
use crate::components::call_view::tracks::TrackRef;
use crate::components::stream_spectators_popout::use_stream_spectators;
use crate::engine::stream_keys::get_stream_key;
use crate::hooks::stream_watch::select_call_channel;
use crate::relay::participants::{participants, VideoSource};
use crate::state::pip::{pip, PiPContent};
use base::tr;
use css::PiPOverlay as styles;
use ::state::user::nickname_utils::get_nickname;
use ::state::{channels, users};
use ui::commands::context_menu_commands;
use ui_base::accessibility::accessibility;
use ui_base::focus_ring::FocusRingScope;
use ui_base::motion::{self, use_motion_value, MotionStyle, Transition};
use ui_base::panes::{FloatingPaneResizeHandles, ResizeEdge};
use view::dom;
use view::prelude::*;

/// The shared screen that is watched, in a small pane over the rest of the window.
#[component]
pub fn PiPOverlay() -> Node {
    let (Some(content), Some(body)) = (pip().content(), dom::document().body()) else { return Node::Empty };
    portal(jsx! { <PiPOverlayInner key="pip-overlay" content={content} /> }, &body)
}

#[component]
fn PiPOverlayInner(content: PiPContent) -> Node {
    let PiPContent { identity: _, user, connection, channel, guild } = content;
    let corner = pip().corner();
    let pane = use_pane(corner);
    let container = use_ref(|| None::<HtmlElement>);
    let stream_key = get_stream_key(guild, Some(channel), &connection);
    let viewers = use_stream_spectators(Some(&stream_key), user);
    let shown = channels().get_channel(channel);
    let name = users().get_user(user).map(|user| get_nickname(&user, guild, Some(channel))).unwrap_or_default();
    let track = participants().get(user, &connection).map(|participant| TrackRef {
        published: participant.screen_share,
        participant,
        source: VideoSource::ScreenShare,
    });
    let return_to_call = Callback::new(move |()| select_call_channel(guild, Some(channel)));
    let is_dragging = pane.is_dragging.get();
    let resize_edge = pane.resize_edge.get();
    let reduced = accessibility().use_reduced_motion();
    // As one transform with the place: a `scale` of its own would move the pane too.
    let scale = use_motion_value(1.0);
    use_layout_effect((is_dragging, reduced), with!((scale) move || scale.set(if is_dragging && !reduced { 1.02 } else { 1.0 })));
    let place = MotionStyle::from(style! {})
        .with("scale", &scale)
        .with("x", &pane.x)
        .with("y", &pane.y)
        .with("width", &pane.width);
    let transition = if reduced { Transition::tween(0.0) } else { Transition::spring(520.0, 38.0).mass(0.8) };
    let double_click = with!((pane, return_to_call) move |event: MouseEvent| {
        event.stop_propagation();
        if !pane.is_held() {
            return_to_call.run();
        }
    });
    let context_menu = |event: MouseEvent| {
        context_menu_commands::open_from_event(&event, |_| jsx! { <PiPOverlayContextMenu /> }, Default::default());
    };
    let grip = opposite_corner(corner);
    let start_resize = Callback::new(with!((pane) move |(edge, event): (ResizeEdge, PointerEvent)| pane.start_resize(edge, &event)));
    let grip_key = Callback::new(with!((pane) move |event: KeyboardEvent| pane.grip_key_down(&event, grip)));
    let grip_double_click = Callback::new(with!((pane) move |event: MouseEvent| {
        event.stop_propagation();
        pane.reset_width();
    }));
    let tile = track.zip(shown.clone()).map(|(track, channel)| jsx! {
        <VoiceParticipantTile track={track} channel={channel} isPinned={false} showFocusIndicator={false} hideMetadata={true}
            renderFocusedPlaceholder={false} presentation={TilePresentation::FocusMain} group={None} />
    });
    jsx! {
        <motion::Div ref={container} className={cx![styles::container, (is_dragging || resize_edge.is_some(), styles::containerInteractionActive)]}
            style={place} onPointerDown={with!((pane) move |event: PointerEvent| pane.start_drag(&event))} onContextMenu={context_menu}
            onDoubleClick={double_click} data-resize-edge={resize_edge.map(ResizeEdge::as_str)} transition={transition}
            data-flx="voice.pi-p-overlay.pi-p-overlay-inner.container">
            <FocusRingScope containerRef={container}>
                {tile}
                <div className={styles::hoverOverlay} data-flx="voice.pi-p-overlay.pi-p-overlay-inner.hover-overlay">
                    <PiPHeader channelName={shown.and_then(|channel| channel.name.clone()).unwrap_or_default()} onReturnToCall={return_to_call} />
                    <PiPFooter displayName={name} viewerCount={viewers.len()} />
                </div>
                <FloatingPaneResizeHandles label={tr!("Resize picture-in-picture")} onResizeStart={start_resize} gripCorner={grip}
                    onGripKeyDown={grip_key} onGripDoubleClick={grip_double_click} />
            </FocusRingScope>
        </motion::Div>
    }
}
