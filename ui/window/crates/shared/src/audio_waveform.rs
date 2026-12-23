// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/AudioWaveform.tsx

use base::tr;
use css::AudioWaveform as styles;
use std::rc::Rc;
use view::prelude::*;
use web::{AudioBuffer, CanvasRenderingContext2d, Element, HtmlCanvasElement};

/// The lowest and the highest sample of each part of the sound.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioWaveformPeaks(pub Vec<(f64, f64)>);

pub fn compute_peaks(buffer: &AudioBuffer, target_bins: usize) -> AudioWaveformPeaks {
    let channels: Vec<Vec<f32>> =
        (0..buffer.number_of_channels()).filter_map(|channel| buffer.get_channel_data(channel).ok()).collect();
    peaks_of(&channels, target_bins)
}

fn peaks_of(channels: &[Vec<f32>], target_bins: usize) -> AudioWaveformPeaks {
    let bins = target_bins.max(1);
    let length = channels.first().map_or(0, Vec::len);
    let per_bin = (length / bins).max(1);
    let peak = |bin: usize| {
        let start = (bin * per_bin).min(length);
        let end = if bin == bins - 1 { length } else { length.min(start + per_bin) };
        let (mut lo, mut hi) = (1.0_f64, -1.0_f64);
        for i in start..end {
            let sum: f64 = channels.iter().filter_map(|channel| channel.get(i)).map(|sample| f64::from(*sample)).sum();
            let sample = sum / channels.len() as f64;
            lo = lo.min(sample);
            hi = hi.max(sample);
        }
        (if lo == 1.0 { 0.0 } else { lo }, if hi == -1.0 { 0.0 } else { hi })
    };
    AudioWaveformPeaks((0..bins).map(peak).collect())
}

fn normalizer(peaks: &AudioWaveformPeaks) -> f64 {
    let max = peaks.0.iter().flat_map(|(lo, hi)| [lo.abs(), hi.abs()]).filter(|size| size.is_finite()).fold(0.0, f64::max);
    if max > 0.0 { max } else { 1.0 }
}

fn draw(canvas: &HtmlCanvasElement, peaks: &AudioWaveformPeaks) -> Option<()> {
    let window = canvas.owner_document()?.default_view()?;
    let dpr = Some(window.device_pixel_ratio()).filter(|ratio| ratio.is_finite() && *ratio > 0.0).unwrap_or(1.0);
    let rect = canvas.get_bounding_client_rect();
    let width = (rect.width() * dpr).round().max(1.0);
    let height = (rect.height() * dpr).round().max(1.0);
    if canvas.width() != width as u32 {
        canvas.set_width(width as u32);
    }
    if canvas.height() != height as u32 {
        canvas.set_height(height as u32);
    }
    let context: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.unchecked_into();
    context.clear_rect(0.0, 0.0, width, height);
    let mid = height / 2.0;
    let padding = (4.0 * dpr).max((height * 0.08).round()).min((mid - 1.0).max(0.0));
    let amplitude = (mid - padding).max(1.0);
    let bar_width = dpr.floor().max(1.0);
    let computed = window.get_computed_style(canvas).ok()??;
    let color = ["--text-tertiary", "--text-secondary"].iter().find_map(|name| {
        computed.get_property_value(name).ok().map(|value| value.trim().to_owned()).filter(|value| !value.is_empty())
    });
    context.set_fill_style_str(color.as_deref().unwrap_or("#b5bac1"));
    let step = width / peaks.0.len().max(1) as f64;
    let normalizer = normalizer(peaks);
    let at = |value: f64| (mid - value * amplitude).min(height - padding).max(padding);
    for (index, (lo, hi)) in peaks.0.iter().enumerate() {
        let (lo, hi) = ((lo / normalizer).clamp(-1.0, 1.0), (hi / normalizer).clamp(-1.0, 1.0));
        let (top, bottom) = (at(lo.max(hi)), at(lo.min(hi)));
        context.fill_rect((index as f64 * step).floor(), top, bar_width, (bottom - top).max(1.0));
    }
    Some(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioSelection {
    pub start: f64,
    pub end: f64,
}

/// What a selection may be: how short, how long, and how long the sound is.
#[derive(Clone, Copy)]
struct Limits {
    min: f64,
    max: f64,
    duration: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum DragMode {
    Start,
    End,
    Region,
}

#[derive(Clone, Copy)]
struct Drag {
    mode: DragMode,
    pointer_id: i32,
    origin_x: f64,
    origin: AudioSelection,
}

impl Drag {
    fn moved(self, delta: f64, limits: Limits) -> AudioSelection {
        let AudioSelection { start, end } = self.origin;
        match self.mode {
            DragMode::Start => {
                let moved = (start + delta).max(0.0).min(end - limits.min);
                AudioSelection { start: if end - moved > limits.max { end - limits.max } else { moved }, end }
            }
            DragMode::End => {
                let moved = (end + delta).max(start + limits.min).min(limits.duration);
                AudioSelection { start, end: if moved - start > limits.max { start + limits.max } else { moved } }
            }
            DragMode::Region => {
                let span = end - start;
                let moved = (start + delta).max(0.0);
                let moved = if moved + span > limits.duration { limits.duration - span } else { moved };
                AudioSelection { start: moved, end: moved + span }
            }
        }
    }
}

/// A sound's shape with two handles that choose a part of it. All times are seconds.
#[component]
pub fn AudioWaveform(
    peaks: Option<Rc<AudioWaveformPeaks>>,
    duration: f64,
    selection: AudioSelection,
    min_selection: f64,
    max_selection: f64,
    playhead: Option<f64>,
    on_selection_change: Callback<AudioSelection>,
    data_flx: Option<Str>,
) -> Node {
    let root = use_ref(|| None::<Element>);
    let canvas = use_ref(|| None::<Element>);
    let drag = use_ref(|| None::<Drag>);
    let dragging_region = use_state(|| false);
    let safe_duration = if duration > 0.0 { duration } else { 1.0 };
    let percent = |seconds: f64| (seconds / safe_duration).clamp(0.0, 1.0) * 100.0;
    let (start, end) = (percent(selection.start), percent(selection.end));

    use_effect(peaks.clone(), move || {
        let render = move || {
            if let (Some(canvas), Some(peaks)) = (canvas.get(), &peaks) {
                let _ = draw(canvas.unchecked_ref(), peaks);
            }
        };
        render();
        Listener::new(&dom::window(), "resize", move |_: web::Event| render())
    });

    let begin_drag = move |mode: DragMode| {
        move |e: PointerEvent| {
            if e.pointer_type() == "mouse" && e.button() != 0 {
                return;
            }
            e.prevent_default();
            e.stop_propagation();
            if let Some(target) = e.target().and_then(|target| target.dyn_into::<Element>().ok()) {
                let _ = target.set_pointer_capture(e.pointer_id());
            }
            drag.set(Some(Drag { mode, pointer_id: e.pointer_id(), origin_x: dom::client_x(&e), origin: selection }));
            if mode == DragMode::Region {
                dragging_region.set(true);
            }
        }
    };
    let limits = Limits { min: min_selection, max: max_selection, duration: safe_duration };
    let on_pointer_move = move |e: PointerEvent| {
        let Some(drag) = drag.get().filter(|drag| drag.pointer_id == e.pointer_id()) else { return };
        let Some(root) = root.get() else { return };
        let width = root.get_bounding_client_rect().width().max(1.0);
        on_selection_change.call(drag.moved((dom::client_x(&e) - drag.origin_x) / width * safe_duration, limits));
    };
    let end_drag = move |e: PointerEvent| {
        if drag.get().is_none_or(|drag| drag.pointer_id != e.pointer_id()) {
            return;
        }
        if let Some(target) = e.target().and_then(|target| target.dyn_into::<Element>().ok()) {
            let _ = target.release_pointer_capture(e.pointer_id());
        }
        drag.set(None);
        dragging_region.set(false);
    };
    let handle = |label: Str, at: f64, now: f64, mode: DragMode, data_flx: &'static str| {
        jsx! {
            <div className={styles::handle} style={style! { "left" => format!("{at}%") }} onPointerDown={begin_drag(mode)}
                role="slider" aria-label={label} aria-valuemin={0} aria-valuemax={safe_duration} aria-valuenow={now}
                tabIndex={0} data-flx={data_flx} />
        }
    };
    jsx! {
        <div ref={root} className={styles::root} onPointerMove={on_pointer_move} onPointerUp={end_drag}
            onPointerCancel={end_drag} data-flx={data_flx}>
            <canvas ref={canvas} className={styles::canvas} aria-hidden={true} data-flx="voice.audio-waveform.canvas" />
            <div className={cx![styles::selection, dragging_region.get().then_some(styles::selectionDragging)]}
                style={style! { "left" => format!("{start}%"), "width" => format!("{}%", (end - start).max(0.0)) }}
                onPointerDown={begin_drag(DragMode::Region)} role="presentation"
                data-flx="voice.audio-waveform.selection.region-pointer-down" />
            {handle(tr!("Selection start"), start, selection.start, DragMode::Start, "voice.audio-waveform.handle.start-pointer-down")}
            {handle(tr!("Selection end"), end, selection.end, DragMode::End, "voice.audio-waveform.handle.end-pointer-down")}
            {playhead.filter(|seconds| *seconds >= 0.0).map(|seconds| jsx! {
                <div className={styles::playhead} style={style! { "left" => format!("{}%", percent(seconds)) }}
                    aria-hidden={true} data-flx="voice.audio-waveform.playhead" />
            })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Limits = Limits { min: 1.0, max: 6.0, duration: 10.0 };

    fn moved(mode: DragMode, delta: f64) -> (f64, f64) {
        let origin = AudioSelection { start: 2.0, end: 5.0 };
        let next = Drag { mode, pointer_id: 1, origin_x: 0.0, origin }.moved(delta, LIMITS);
        (next.start, next.end)
    }

    #[test]
    fn handles_keep_the_selection_within_its_limits() {
        assert_eq!(moved(DragMode::Start, 9.0), (4.0, 5.0));
        assert_eq!(moved(DragMode::Start, -9.0), (0.0, 5.0));
        assert_eq!(moved(DragMode::End, 9.0), (2.0, 8.0));
        assert_eq!(moved(DragMode::End, -9.0), (2.0, 3.0));
    }

    #[test]
    fn a_moved_selection_keeps_its_length() {
        assert_eq!(moved(DragMode::Region, -9.0), (0.0, 3.0));
        assert_eq!(moved(DragMode::Region, 9.0), (7.0, 10.0));
    }

    #[test]
    fn peaks_are_the_mean_of_the_channels() {
        let peaks = peaks_of(&[vec![0.5, -0.5, 0.0, 1.0], vec![0.5, 0.0, 0.0, 0.0]], 2);
        assert_eq!(peaks.0, [(-0.25, 0.5), (0.0, 0.5)]);
        assert_eq!(peaks_of(&[], 2).0, [(0.0, 0.0), (0.0, 0.0)]);
    }
}
