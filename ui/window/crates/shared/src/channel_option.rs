// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelOptionLabel.tsx

use base::Id;
use css::ChannelOptionLabel;
use state::channels;
use state::slots::{self, CHANNEL_ICON};
use ui::combobox::ComboboxOption;
use view::prelude::*;

/// `renderChannelOption`: for a list of channels to choose from, with their ids as values.
pub fn render_channel_option((option, _): (ComboboxOption, bool)) -> Node {
    let channel = option.value.as_deref().and_then(|id| id.parse::<u64>().ok()).and_then(|id| channels().get_channel(Id(id)));
    jsx! {
        <span className={ChannelOptionLabel::row} data-flx="channel.channel-option-label.row">
            {channel.map(|channel| CHANNEL_ICON.call(slots::ChannelIcon {
                channel: Some(channel.id),
                kind: channel.kind,
                class_name: ChannelOptionLabel::icon.into(),
                data_flx: "channel.channel-option-label.icon".into(),
                size: None,
            }))}
            <span className={ChannelOptionLabel::label} data-flx="channel.channel-option-label.label">{option.label}</span>
        </span>
    }
}
