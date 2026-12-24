// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/media_player/hooks/useMediaProgress.ts

use super::seek_utils::*;
use view::prelude::*;
use view::web::HtmlMediaElement;

const SEEK_SETTLED_TOLERANCE_SECONDS: f64 = 0.5;

/// How far a recording is.
#[derive(Clone, Copy)]
pub struct MediaProgress {
    media: Ref<Option<HtmlMediaElement>>,
    current_time: State<f64>,
    duration: State<f64>,
    buffered: State<Vec<BufferedSpan>>,
    pending: State<Option<f64>>,
    is_dragging: Ref<bool>,
    /// Asked for before the length was known.
    deferred: Ref<Option<f64>>,
    fallback: Ref<f64>,
}

impl MediaProgress {
    pub fn current_time(self) -> f64 {
        self.current_time.get()
    }
    pub fn duration(self) -> f64 {
        self.duration.get()
    }
    pub fn buffered(self) -> Vec<BufferedSpan> {
        self.buffered.get()
    }
    /// In percent.
    pub fn progress(self) -> f64 {
        let duration = self.duration.get();
        let played = if duration > 0.0 { self.current_time.get() / duration * 100.0 } else { 0.0 };
        self.pending.get().unwrap_or(played)
    }

    fn set_duration(self, raw: f64) {
        let before = rx::untracked(|| self.duration.get());
        self.duration.set(match () {
            _ if raw.is_finite() && raw > 0.0 => raw,
            _ if before > 0.0 => before,
            _ => self.fallback.get(),
        });
    }

    /// Shows a place without going there.
    pub fn preview_seek_to_percentage(self, percentage: f64) {
        let percentage = clamp_percentage(percentage);
        self.pending.set(Some(percentage));
        let duration = effective_media_duration(self.media.get().as_ref(), self.fallback.get());
        if duration > 0.0 {
            self.current_time.set(percentage / 100.0 * duration);
        }
    }
    pub fn seek_to_percentage(self, percentage: f64) {
        let percentage = clamp_percentage(percentage);
        let media = self.media.get();
        let duration = effective_media_duration(media.as_ref(), 0.0);
        self.pending.set(Some(percentage));
        if let Some(media) = media.filter(|_| duration > 0.0) {
            let time = percentage / 100.0 * duration;
            self.deferred.set(None);
            go_to(&media, time);
            self.current_time.set(time);
            return;
        }
        self.deferred.set(Some(percentage));
        let fallback = self.fallback.get();
        if fallback > 0.0 {
            self.current_time.set(percentage / 100.0 * fallback);
        }
    }
    pub fn start_seeking(self) {
        self.is_dragging.set(true);
    }
    pub fn end_seeking(self) {
        self.is_dragging.set(false);
        if read_pending_seek_target(self.media.get().as_ref()).is_none() {
            self.pending.set(None);
        }
    }

    fn loaded(self, media: &HtmlMediaElement) {
        self.set_duration(media.duration());
        let duration = effective_media_duration(Some(media), 0.0);
        if let Some(percentage) = self.deferred.get().filter(|_| duration > 0.0) {
            self.deferred.set(None);
            let time = percentage / 100.0 * duration;
            go_to(media, time);
            self.current_time.set(time);
        }
    }
    fn moved(self, media: &HtmlMediaElement) {
        let is_there = |target: f64| (media.current_time() - target).abs() <= SEEK_SETTLED_TOLERANCE_SECONDS;
        if read_pending_seek_target(Some(media)).is_some_and(is_there) {
            clear_pending_seek_target(media);
        }
        let is_waiting = read_pending_seek_target(Some(media)).is_some() || self.deferred.get().is_some();
        if !self.is_dragging.get() && !is_waiting {
            self.current_time.set(media.current_time());
            self.pending.set(None);
        }
    }
}

pub fn use_media_progress(media: Ref<Option<HtmlMediaElement>>, initial_duration: Option<f64>) -> MediaProgress {
    let initial = initial_duration.unwrap_or(0.0);
    let progress = MediaProgress {
        media,
        current_time: use_state(|| 0.0),
        duration: use_state(|| initial),
        buffered: use_state(Vec::new),
        pending: use_state(|| None),
        is_dragging: use_ref(|| false),
        deferred: use_ref(|| None),
        fallback: use_ref(|| initial),
    };
    use_effect(initial, move || progress.fallback.set(initial));
    use_effect((), move || {
        let media = media.get()?;
        let on = |kind: &'static str, told: fn(MediaProgress, &HtmlMediaElement)| {
            let heard = media.clone();
            Listener::new(&media, kind, move |_: web::Event| told(progress, &heard))
        };
        let listeners = [
            on("loadedmetadata", MediaProgress::loaded),
            on("durationchange", |progress, media| progress.set_duration(media.duration())),
            on("timeupdate", MediaProgress::moved),
            on("progress", |progress, media| progress.buffered.set(collect_buffered_spans(media))),
            on("seeked", |progress, media| {
                clear_pending_seek_target(media);
                progress.current_time.set(media.current_time());
                if !progress.is_dragging.get() {
                    progress.pending.set(None);
                }
            }),
            on("ended", |progress, media| {
                clear_pending_seek_target(media);
                progress.current_time.set(media.current_time());
            }),
            on("emptied", |progress, media| {
                clear_pending_seek_target(media);
                progress.deferred.set(None);
                progress.pending.set(None);
                progress.buffered.set(Vec::new());
            }),
        ];
        progress.set_duration(media.duration());
        if media.ready_state() >= HtmlMediaElement::HAVE_METADATA {
            progress.current_time.set(media.current_time());
            progress.buffered.set(collect_buffered_spans(&media));
        }
        Some(Cleanup::new(move || drop(listeners)))
    });
    progress
}
