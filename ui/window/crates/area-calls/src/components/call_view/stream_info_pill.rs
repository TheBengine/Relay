// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/{StreamInfoPill.tsx, useStreamTrackInfo.ts}

use super::tile_info::number;
use crate::relay::frame_tracks::{frame_tracks, TrackInfo};
use base::tr;
use css::StreamInfoPill as styles;
use shared::live_badge::LiveBadge;
use view::prelude::*;

const RESOLUTIONS: [(u32, &str); 6] = [(480, "480p"), (240, "240p"), (720, "720p"), (1080, "1080p"), (1440, "1440p"), (2160, "4K")];
/// The present window reads both again whenever LiveKit tells something; that does not happen here.
const REFRESH_MS: i32 = 1000;

fn resolution_label(height: u32) -> &'static str {
    RESOLUTIONS.iter().min_by_key(|(value, _)| value.abs_diff(height)).map_or("", |(_, label)| label)
}

/// Size and speed of a shared screen that arrives.
pub fn use_stream_track_info(stream: Option<Str>) -> Option<TrackInfo> {
    let info = use_state(|| None::<TrackInfo>);
    use_effect(stream.clone(), move || {
        let Some(stream) = stream else {
            info.set(None);
            return None;
        };
        let update = move || info.set(frame_tracks().info(&stream));
        update();
        Some(Timer::every(REFRESH_MS, update))
    });
    info.get()
}

/// `on_tile`: over a picture, with "Live" beside it.
#[component]
pub fn StreamInfoPill(info: TrackInfo, class_name: Option<Str>, on_tile: bool) -> Node {
    let resolution = resolution_label(info.height);
    let label = match info.fps {
        0 => Str::from(resolution),
        fps => tr!("{resolution} {fps} FPS", resolution = resolution, fps = number(fps as usize)),
    };
    jsx! {
        <div className={cx![styles::container, on_tile.then_some(styles::containerOnTile), class_name]} data-flx="voice.stream-info-pill.container">
            <span className={cx![styles::pill, on_tile.then_some(styles::pillOnTile)]} data-flx="voice.stream-info-pill.pill">{label}</span>
            {on_tile.then(|| jsx! { <LiveBadge onVoiceTile={true} /> })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::resolution_label;

    #[test]
    fn the_nearest_resolution_is_named() {
        for (height, label) in [(100, "240p"), (360, "480p"), (720, "720p"), (1000, "1080p"), (1200, "1080p"), (3000, "4K")] {
            assert_eq!(resolution_label(height), label);
        }
    }
}
