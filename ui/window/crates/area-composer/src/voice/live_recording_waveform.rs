// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/LiveRecordingWaveform.tsx

use css::LiveRecordingWaveform as styles;
use std::rc::Rc;
use ui_base::motion::{self, Transition};
use ui_base::target;
use view::prelude::*;
use view::ResizeWatch;
use web::Element;

const BAR_TOTAL_WIDTH_PX: f64 = 5.0;
const VIEWPORT_HEIGHT_PX: f64 = 96.0;
const RECENT_BAR_COUNT: usize = 8;
const MAX_BAR_HEIGHT_RATIO: f64 = 0.85;
const MIN_VISIBLE_HEIGHT_PX: f64 = 3.0;

fn bar_height(amplitude: f64) -> f64 {
    (amplitude.clamp(0.0, 1.0) * VIEWPORT_HEIGHT_PX * MAX_BAR_HEIGHT_RATIO).max(MIN_VISIBLE_HEIGHT_PX)
}

/// How far the bars are moved, so that the newest is always seen.
fn track_offset(viewport_width: f64, bars: usize) -> f64 {
    if viewport_width > 0.0 { (viewport_width - (bars as f64 * BAR_TOTAL_WIDTH_PX + 16.0)).min(0.0) } else { 0.0 }
}

#[component]
pub fn LiveRecordingWaveform(amplitudes: Rc<Vec<f64>>) -> Node {
    let viewport = use_ref(|| None::<Element>);
    let viewport_width = use_state(|| 0.0);
    use_layout_effect((), move || {
        viewport.get().map(|node| {
            viewport_width.set(f64::from(node.client_width()));
            let measured = node.clone();
            ResizeWatch::new(&[&node], move |_| viewport_width.set(f64::from(measured.client_width())))
        })
    });
    let recent_from = amplitudes.len().saturating_sub(RECENT_BAR_COUNT);
    let bars = amplitudes.iter().enumerate().map(|(index, amplitude)| {
        jsx! {
            <div key={index} className={cx![styles::bar, (index >= recent_from).then_some(styles::barRecent)]}
                style={style! { "height" => format!("{}px", bar_height(*amplitude)) }} data-flx="voice.live-recording-waveform.bar" />
        }
    });
    jsx! {
        <div ref={viewport} className={styles::viewport} aria-hidden={true} data-flx="voice.live-recording-waveform.viewport">
            <motion::Div className={styles::track} animate={target! { "x" => track_offset(viewport_width.get(), amplitudes.len()) }}
                transition={Transition::spring(140.0, 22.0).mass(0.6)} data-flx="voice.live-recording-waveform.track">
                {bars.collect::<Vec<_>>()}
            </motion::Div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::{bar_height, track_offset};

    #[test]
    fn the_newest_bar_stays_in_view() {
        assert_eq!(track_offset(0.0, 50), 0.0);
        assert_eq!(track_offset(300.0, 10), 0.0);
        assert_eq!(track_offset(300.0, 100), -216.0);
    }

    #[test]
    fn silence_is_still_drawn() {
        assert_eq!(bar_height(0.0), 3.0);
        assert_eq!(bar_height(2.0), 96.0 * 0.85);
    }
}
