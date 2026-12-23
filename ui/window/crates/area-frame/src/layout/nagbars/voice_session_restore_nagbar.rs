// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/app_layout/nagbars/VoiceSessionRestoreNagbar.tsx

use super::nagbar::Nagbar;
use super::nagbar_button::NagbarButton;
use super::nagbar_content::NagbarContent;
use super::nagbar_tones;
use crate::awaiting::user_area::{clear_voice_snapshot, dm_display_name, product_name, restore_voice_session, voice_snapshot};
use base::constants::channel_constants::channel_types::{DM, GROUP_DM};
use base::tr;
use host::log::Logger;
use state::slots::ACTIVE_CALL;
use state::Channel;
use view::prelude::*;

pub(super) fn is_direct_call_channel(channel: &Channel) -> bool {
    matches!(channel.kind, DM | GROUP_DM)
}

fn restore_nagbar_message(channel: &Channel) -> Option<Str> {
    if is_direct_call_channel(channel) {
        return ACTIVE_CALL.call(channel.id).then(|| {
            tr!(
                "{productName} restarted while you were connected to the call in {directCallName}.",
                productName = product_name(),
                directCallName = dm_display_name(channel)
            )
        });
    }
    let guild = state::guilds().get_guild(channel.guild_id.filter(|_| channel.is_voice_like())?)?;
    let channel_name = channel.name.as_deref().unwrap_or_default().trim();
    let community_name = guild.name.trim();
    (!channel_name.is_empty() && !community_name.is_empty()).then(|| {
        tr!(
            "{productName} restarted while you were connected to the {channelName} channel in the {communityName} community.",
            productName = product_name(),
            channelName = channel_name,
            communityName = community_name
        )
    })
}

#[component]
pub fn VoiceSessionRestoreNagbar() -> Node {
    let submitting = use_state(|| false);
    let snapshot = voice_snapshot(host::session::session().user_id());
    let channel = snapshot.as_ref().and_then(|snapshot| state::channels().get_channel(snapshot.channel));
    let message = channel.as_ref().and_then(|channel| restore_nagbar_message(channel));
    let (Some(snapshot), Some(channel), Some(message)) = (snapshot, channel, message) else { return Node::Empty };
    let handle_reconnect = move || {
        if is_direct_call_channel(&channel) && !untracked(|| ACTIVE_CALL.call(channel.id)) {
            clear_voice_snapshot();
            return;
        }
        submitting.set(true);
        view::spawn(with!((snapshot) async move {
            if let Err(error) = restore_voice_session(snapshot).await {
                Logger::new("VoiceSessionRestoreNagbar").error(format!("Failed to restore voice session: {error}"));
            }
            submitting.set(false);
        }));
    };
    let tone = nagbar_tones::VOICE;
    jsx! {
        <Nagbar backgroundColor={tone.background_color} textColor={tone.text_color}>
            <NagbarContent message={message}
                actions={jsx! {
                    <>
                        <NagbarButton onClick={clear_voice_snapshot} disabled={submitting.get()}>{tr!("Not now")}</NagbarButton>
                        <NagbarButton onClick={handle_reconnect} submitting={submitting.get()}>{tr!("Reconnect")}</NagbarButton>
                    </>
                }} />
        </Nagbar>
    }
}
