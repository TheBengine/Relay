// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/media_player/utils/MediaSeekUtils.ts and MediaConstants.ts

use view::prelude::*;
use view::web::HtmlMediaElement;

pub const PLAYBACK_RATES: [f64; 4] = [1.0, 1.5, 2.0, 0.75];
pub const SEEK_STEP: f64 = 10.0;
const MIN_BUFFERED_RANGE_SECONDS: f64 = 1.0;
const PLAYHEAD_SNAP_THRESHOLD_SECONDS: f64 = 0.5;
const PLAYHEAD_CONVERGENCE_RATE: f64 = 0.1;

/// Which part of the recording is there already, as parts of one.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BufferedSpan {
    pub offset: f64,
    pub span: f64,
}

thread_local! {
    static PENDING_SEEK_TARGETS: js_sys::WeakMap = js_sys::WeakMap::new();
}

/// Remembers where the recording was told to go until it is there.
pub fn arm_pending_seek_target(media: &HtmlMediaElement, time: f64) {
    PENDING_SEEK_TARGETS.with(|targets| targets.set(media, &time.into()));
}
pub fn read_pending_seek_target(media: Option<&HtmlMediaElement>) -> Option<f64> {
    PENDING_SEEK_TARGETS.with(|targets| targets.get(media?).as_f64())
}
pub fn clear_pending_seek_target(media: &HtmlMediaElement) {
    PENDING_SEEK_TARGETS.with(|targets| targets.delete(media));
}

/// Tells it to go to `time` and remembers that.
pub fn go_to(media: &HtmlMediaElement, time: f64) {
    arm_pending_seek_target(media, time);
    media.set_current_time(time);
}

pub fn clamp_percentage(percentage: f64) -> f64 {
    if percentage.is_finite() { percentage.clamp(0.0, 100.0) } else { 0.0 }
}

pub fn clamp_media_time(time: f64, duration: f64) -> f64 {
    match () {
        _ if !time.is_finite() => 0.0,
        _ if !duration.is_finite() || duration <= 0.0 => time.max(0.0),
        _ => time.clamp(0.0, duration),
    }
}

/// How long it is as far as the browser knows, else `fallback`, else 0.
pub fn effective_media_duration(media: Option<&HtmlMediaElement>, fallback: f64) -> f64 {
    let is_length = |length: &f64| length.is_finite() && *length > 0.0;
    media.map(|media| media.duration()).filter(is_length).or(Some(fallback).filter(is_length)).unwrap_or(0.0)
}

pub fn seek_percentage_from_client_x(client_x: f64, left: f64, width: f64) -> f64 {
    if !width.is_finite() || width <= 0.0 { 0.0 } else { clamp_percentage((client_x - left) / width * 100.0) }
}

pub fn collect_buffered_spans(media: &HtmlMediaElement) -> Vec<BufferedSpan> {
    let duration = effective_media_duration(Some(media), 0.0);
    if duration <= 0.0 {
        return Vec::new();
    }
    let ranges = media.buffered();
    (0..ranges.length())
        .filter_map(|index| {
            let (start, end) = (ranges.start(index).ok()?, ranges.end(index).ok()?);
            if !start.is_finite() || !end.is_finite() || end - start < MIN_BUFFERED_RANGE_SECONDS {
                return None;
            }
            let offset = (start / duration).clamp(0.0, 1.0);
            let span = ((end - start) / duration).min(1.0 - offset).max(0.0);
            (span > 0.0).then_some(BufferedSpan { offset, span })
        })
        .collect()
}

/// Stops it and lets the browser forget what it has of it.
pub fn detach_media_element_source(media: &HtmlMediaElement) {
    let _ = media.pause();
    let _ = media.remove_attribute("src");
    media.load();
}

/// `useMediaSourceRelease`
pub fn use_media_source_release(media: Ref<Option<HtmlMediaElement>>) {
    use_layout_effect((), move || {
        let known = media.get();
        move || {
            if let Some(media) = known {
                detach_media_element_source(&media);
            }
        }
    });
}

/// Where the thumb is drawn between two reports of the browser, which come only a few times in a second.
pub fn step_playhead_prediction(predicted: Option<f64>, actual: f64, elapsed: f64, rate: f64) -> f64 {
    let Some(predicted) = predicted.filter(|predicted| predicted.is_finite()) else {
        return if actual.is_finite() { actual.max(0.0) } else { 0.0 };
    };
    let rate = if rate.is_finite() && rate > 0.0 { rate } else { 1.0 };
    let elapsed = if elapsed.is_finite() && elapsed > 0.0 { elapsed } else { 0.0 };
    let advanced = predicted + elapsed * rate;
    if !actual.is_finite() {
        return advanced.max(0.0);
    }
    let error = actual - advanced;
    if error.abs() > PLAYHEAD_SNAP_THRESHOLD_SECONDS {
        return actual.max(0.0);
    }
    (advanced + PLAYHEAD_CONVERGENCE_RATE * error).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_stay_inside() {
        assert_eq!(clamp_media_time(-3.0, 10.0), 0.0);
        assert_eq!(clamp_media_time(30.0, 10.0), 10.0);
        assert_eq!(clamp_media_time(30.0, f64::NAN), 30.0);
        assert_eq!(seek_percentage_from_client_x(60.0, 10.0, 100.0), 50.0);
        assert_eq!(seek_percentage_from_client_x(60.0, 10.0, 0.0), 0.0);
    }

    #[test]
    fn the_playhead_follows_and_jumps() {
        assert_eq!(step_playhead_prediction(None, 4.0, 1.0, 1.0), 4.0);
        assert_eq!(step_playhead_prediction(Some(4.0), 4.1, 0.1, 1.0), 4.1);
        assert_eq!(step_playhead_prediction(Some(4.0), 9.0, 0.1, 1.0), 9.0);
    }
}
