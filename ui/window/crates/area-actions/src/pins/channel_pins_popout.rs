// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/popouts/ChannelPinsPopout.tsx

use super::channel_pins_content::ChannelPinsContent;
use base::tr;
use css::ChannelPinsPopout as styles;
use host::storage::keys::UI_CHANNEL_PINS_POPOUT_SIZE;
use icons::PushPinIcon;
use state::Channel;
use std::rc::Rc;
use ui_base::panes::{
    use_resizable_pane, PaneSize, ResizablePaneHandles, ResizeEdge, UseResizablePaneOptions, RESIZABLE_PANE_DEFAULT_VIEWPORT_PADDING,
};
use ui_base::theme::rem_from_px;
use view::prelude::*;

fn handle_label(edge: ResizeEdge) -> Str {
    match edge {
        ResizeEdge::Top => tr!("Resize pinned messages from the top edge"),
        ResizeEdge::Bottom => tr!("Resize pinned messages from the bottom edge"),
        ResizeEdge::Left => tr!("Resize pinned messages from the left edge"),
        ResizeEdge::Right => tr!("Resize pinned messages from the right edge"),
        ResizeEdge::TopLeft => tr!("Resize pinned messages from top left"),
        ResizeEdge::TopRight => tr!("Resize pinned messages from top right"),
        ResizeEdge::BottomLeft => tr!("Resize pinned messages from bottom left"),
        ResizeEdge::BottomRight => tr!("Resize pinned messages from bottom right"),
    }
}

#[component]
pub fn ChannelPinsPopout(channel: Rc<Channel>, on_close: Option<Callback>) -> Node {
    let container = use_ref(|| None::<HtmlElement>);
    let pane = use_resizable_pane(
        container,
        UseResizablePaneOptions {
            storage_key: UI_CHANNEL_PINS_POPOUT_SIZE,
            default_size: PaneSize { width: 480.0, height: 640.0 },
            min_size: PaneSize { width: 320.0, height: 200.0 },
            width_snap: None,
            viewport_padding: RESIZABLE_PANE_DEFAULT_VIEWPORT_PADDING,
            resizing_class_name: "channel-pins-popout-resizing",
            cursor_property: "--channel-pins-popout-resize-cursor",
        },
    );
    let size = pane.size();
    jsx! {
        <div ref={container} className={styles::container}
            style={style! { "width" => rem_from_px(size.width), "height" => rem_from_px(size.height) }}
            data-flx="channel.channel-pins-popout.container">
            <div className={styles::header} data-flx="channel.channel-pins-popout.header">
                <PushPinIcon className={styles::iconLarge} data-flx="channel.channel-pins-popout.icon-large" />
                <h1 className={styles::title} data-flx="channel.channel-pins-popout.title">{tr!("Pinned messages")}</h1>
            </div>
            <div className={styles::body} data-flx="channel.channel-pins-popout.body">
                <ChannelPinsContent channel={channel} onJump={on_close} />
            </div>
            <ResizablePaneHandles pane={pane} label={handle_label as fn(ResizeEdge) -> Str} />
        </div>
    }
}
