// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_view/DMChannelView.tsx (its call), for a computer

mod call_controls;
mod call_participants_row;

use super::call_view::compact_resize::use_compact_resize;
use super::call_view::fullscreen::use_voice_call_fullscreen_view_state;
use super::voice_e2ee_indicator::VoiceE2EEIndicator;
use super::voice_participant_avatar_entries::use_voice_participant_avatar_entries;
use crate::hooks::use_call_header_state::{call_header_state, ControlsVariant};
use crate::state::compact_voice_call_height::{
    compact_voice_call_height, get_compact_voice_call_expansion_key, COMPACT_VOICE_CALL_HEIGHT_MIN,
};
use base::tr;
use call_controls::CallControls;
use call_participants_row::CallParticipantsRow;
use css::{ChannelIndexPage as page_styles, DMChannelView as styles};
use std::rc::Rc;
use ::state::slots::{ChannelCall, ChannelCallCommands, DirectCall};
use ::state::voice::call_state::Call;
use ::state::Channel;
use view::prelude::*;

/// A hook of the page of a direct conversation or a group.
pub fn use_direct_call(channel: &Rc<Channel>) -> DirectCall {
    let id = channel.id;
    let header = call_header_state(channel);
    let connected = header.controls == ControlsVariant::InCall && header.is_device_in_room;
    let fullscreen = use_voice_call_fullscreen_view_state(connected, format!("dm-call:{id}").into());
    let key = get_compact_voice_call_expansion_key(id, header.call.as_ref().and_then(|call| call.message_id));
    let call = ChannelCall {
        connected,
        popped_out: false,
        fullscreen: fullscreen.request,
        joining: header.controls == ControlsVariant::Connecting,
        expanded: compact_voice_call_height().get_expanded_for_key(&key, false),
        commands: Some(ChannelCallCommands {
            join: Callback::new(move |()| crate::commands::call_commands::join_call(id)),
            open_fullscreen: fullscreen.open,
            close_fullscreen: fullscreen.close,
            set_expanded: Callback::new(with!((key) move |expanded: bool| {
                compact_voice_call_height().set_expanded_for_key(&key, expanded, true);
            })),
        }),
    };
    let ongoing = header.is_ongoing();
    let Some(known) = header.call.filter(|_| ongoing) else {
        return DirectCall { ongoing: false, call, ..DirectCall::default() };
    };
    let (banner, participants) = if connected {
        let row = jsx! { <CallParticipants call={known} channel={channel.clone()} className={Some(styles::compactCallParticipantsRow.into())} /> };
        (Node::Empty, row)
    } else {
        let banner = jsx! {
            <CallBanner call={known} channel={channel.clone()} heightKey={key} controls={header.controls}
                isDeviceInRoom={header.is_device_in_room} />
        };
        (banner, Node::Empty)
    };
    DirectCall { ongoing, call, banner, participants }
}

/// The row with what is known of everybody's sound.
#[component]
fn CallParticipants(call: Rc<Call>, channel: Rc<Channel>, class_name: Option<Str>) -> Node {
    let entries = use_voice_participant_avatar_entries(channel.guild_id, Some(channel.id));
    jsx! { <CallParticipantsRow call={call} channel={channel} entries={entries} className={class_name} /> }
}

/// Above the chat of who is not in the call.
#[component]
fn CallBanner(call: Rc<Call>, channel: Rc<Channel>, height_key: Str, controls: ControlsVariant, is_device_in_room: bool) -> Node {
    let container = use_ref(|| None::<HtmlElement>);
    let resize = use_compact_resize(container, &height_key, true);
    let wrapper_style = style! {
        "height" => resize.height.map(px),
        "min-height" => resize.height.map(|_| px(COMPACT_VOICE_CALL_HEIGHT_MIN)),
        "max-height" => resize.height.map(|_| px(resize.max_height)),
    };
    jsx! {
        <div className={cx![page_styles::compactCallWrapper, resize.is_resizing.then_some(page_styles::compactCallWrapperResizing)]}
            ref={container} style={wrapper_style} data-flx="channel.channel-view.dm-channel-view.compact-call-wrapper">
            <div className={cx![styles::callBanner, styles::callBannerResizable]} data-flx="channel.channel-view.dm-channel-view.div--6">
                <div className={styles::callBannerBody} data-flx="channel.channel-view.dm-channel-view.div--7">
                    <CallParticipants call={call} channel={channel.clone()} />
                </div>
                <footer className={styles::callControlBarSection} data-flx="channel.channel-view.dm-channel-view.footer">
                    <div className={styles::callControlBarInner} data-flx="channel.channel-view.dm-channel-view.div--8">
                        <div className={styles::callControls} data-flx="channel.channel-view.dm-channel-view.div--9">
                            <CallControls controls={controls} channel={channel.id} isDeviceInRoom={is_device_in_room} />
                        </div>
                        {(controls != ControlsVariant::InCall).then(|| jsx! { <VoiceE2EEIndicator channel={channel} /> })}
                    </div>
                </footer>
            </div>
            <div className={styles::compactCallResizeHandle} onPointerDown={resize.on_pointer_down} onKeyDown={resize.on_key_down}
                role="separator" aria-orientation="horizontal" aria-label={tr!("Resize call view")}
                aria-valuemin={COMPACT_VOICE_CALL_HEIGHT_MIN} aria-valuemax={resize.max_height}
                aria-valuenow={resize.height.unwrap_or(COMPACT_VOICE_CALL_HEIGHT_MIN)} tabIndex={0}
                data-flx="channel.channel-view.dm-channel-view.separator.compact-call-resize-key-down">
                <div className={styles::compactCallResizePill} data-flx="channel.channel-view.dm-channel-view.div--10" />
            </div>
        </div>
    }
}
