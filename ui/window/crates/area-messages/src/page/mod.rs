// SPDX-License-Identifier: AGPL-3.0-or-later

//! The channel in the whole window: header, messages, composer and what stands beside them.

pub mod barriers;
pub mod channel_header;
pub mod channel_header_components;
pub mod channel_index_page;
pub mod channel_layout;
pub mod channel_origin_icon;
pub mod channel_page_header_title;
pub mod channel_view;
pub mod in_app_link_utils;
pub mod mature_content_channel_gate;
pub mod modals;
pub mod verification_barrier;

use state::guild::guild_mature_content_agree::{AgreementScope, MatureContentGateReason};
use state::slots;
use view::prelude::*;

pub use channel_header::ChannelHeader;

pub(crate) fn register() {
    in_app_link_utils::register();
    slots::CHANNEL_PAGE.fill(|()| jsx! {
        <channel_layout::ChannelLayout>
            <channel_index_page::ChannelIndexPage />
        </channel_layout::ChannelLayout>
    });
    slots::CHANNEL_ACCESS_GATE.fill(modals::channel_access_gate_modal::open);
    slots::MATURE_CONTENT_GATE.fill(|guild| jsx! {
        <mature_content_channel_gate::MatureContentChannelGate
            guildId={guild}
            reason={MatureContentGateReason::MatureContentCheckRequired}
            scope={AgreementScope::Guild}
        />
    });
    slots::CHANNEL_HEADER.fill(|header| jsx! {
        <ChannelHeader
            channel={header.channel}
            leftContent={header.left}
            voiceCallHeaderSupplement={header.voice_call_supplement}
            showMembersToggle={header.show_members_toggle}
            showPins={!header.hide_pins}
            forceVoiceCallStyle={header.force_voice_call_style}
            memberListDefaultHiddenForChannel={header.member_list_default_hidden}
            onVoiceCallChromePinChange={header.on_chrome_pin}
        />
    });
    slots::BARRIER_BASE.fill(|slots::BarrierShown { icon, message, action }| jsx! {
        <barriers::barrier_components::BarrierBase message={message} action={action} icon={icon} />
    });
    slots::CHANNEL_BARRIER.fill(|barrier| jsx! {
        <barriers::Barrier kind={barrier.kind} channel={barrier.channel} />
    });
}

/// `<ChannelIcon channel={channel} .../>`
pub(crate) fn channel_icon(channel: &state::Channel, class_name: impl Into<Str>, data_flx: &'static str) -> Node {
    slots::CHANNEL_ICON.call(slots::ChannelIcon {
        size: None,
        channel: Some(channel.id),
        kind: channel.kind,
        class_name: class_name.into(),
        data_flx: data_flx.into(),
    })
}
