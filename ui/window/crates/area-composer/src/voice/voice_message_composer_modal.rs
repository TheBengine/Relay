// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/VoiceMessageComposerModal.tsx
// Only the way through Relay's core: the page never has a microphone here.

use super::live_recording_waveform::LiveRecordingWaveform;
use base::constants::voice_message_constants::VOICE_MESSAGE_MIN_SEND_DURATION_MS;
use base::{time, tr, Id};
use css::VoiceMessageComposerModal as styles;
use icons::{ArrowCounterClockwiseIcon, MicrophoneIcon, PaperPlaneRightIcon, PauseIcon, PlayIcon, StopIcon};
use shared::audio_waveform::{compute_peaks, AudioSelection, AudioWaveform, AudioWaveformPeaks};
use state::relay::relay_clips;
use state::user::locale_utils::get_formatting_locale;
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::dialogs::alerts::show_generic_error_modal;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant, Trans};
use ui_base::theme::rem_from_px;
use view::prelude::*;
use view::{spawn, Frame};
use wasm_bindgen_futures::JsFuture;
use web::{AudioBuffer, AudioBufferSourceNode, AudioContext, Response};

const MAX_LIVE_BARS: usize = 600;
const SAMPLE_INTERVAL_MS: f64 = 60.0;
const MIN_DURATION_SECONDS: f64 = VOICE_MESSAGE_MIN_SEND_DURATION_MS as f64 / 1000.0;
const PEAK_BIN_COUNT: usize = 600;

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Idle,
    PermissionError,
    Recording,
    Reviewing,
}

/// A finished recording, as it is reviewed.
#[derive(Clone, PartialEq)]
struct Take {
    sound: AudioBuffer,
    peaks: Rc<AudioWaveformPeaks>,
}

struct Playback {
    node: AudioBufferSourceNode,
    _ended: Listener,
    _frame: Frame,
}

impl Drop for Playback {
    fn drop(&mut self) {
        #[allow(deprecated)]
        let _ = self.node.stop();
        let _ = self.node.disconnect();
    }
}

fn now() -> f64 {
    dom::window().performance().map_or(0.0, |clock| clock.now())
}

fn format_elapsed_ms(value: f64) -> String {
    let value = value.max(0.0) as u64;
    let total = value / 1000;
    format!("{}:{:02}.{}", total / 60, total % 60, value % 1000 / 100)
}

fn format_seconds(value: f64) -> String {
    let options =
        r#"{"style":"unit","unit":"second","unitDisplay":"narrow","minimumFractionDigits":2,"maximumFractionDigits":2}"#;
    time::local_number(value.max(0.0), &get_formatting_locale(), options)
}

async fn decode(context: AudioContext, url: Str) -> Result<AudioBuffer, JsValue> {
    let response: Response = JsFuture::from(dom::window().fetch_with_str(&url)).await?.unchecked_into();
    if !response.ok() {
        return Err(format!("The recording could not be read ({}).", response.status()).into());
    }
    let data = JsFuture::from(response.array_buffer()?).await?;
    Ok(JsFuture::from(context.decode_audio_data(data.unchecked_ref())?).await?.unchecked_into())
}

fn show_error(message: Str) {
    show_generic_error_modal(Some(tr!("Something went wrong")), message);
}

/// All of the window's state: every part of it is a handle.
#[derive(Clone, Copy)]
struct Recorder {
    channel_id: Id,
    stage: State<Stage>,
    error: State<Option<Str>>,
    amplitudes: State<Rc<Vec<f64>>>,
    elapsed_ms: State<f64>,
    take: State<Option<Take>>,
    selection: State<AudioSelection>,
    playhead: State<Option<f64>>,
    is_playing: State<bool>,
    recording: Ref<Option<Frame>>,
    context: Ref<Option<AudioContext>>,
    playback: Ref<Option<Playback>>,
    is_open: Ref<bool>,
    is_sent: Ref<bool>,
}

impl Recorder {
    fn start(self) {
        self.error.set(None);
        spawn(async move {
            let started = relay_clips::start().await;
            if !self.is_open.get() {
                return;
            }
            if let Err(error) = started {
                web::console::warn_2(&"Failed to start mic capture".into(), &format!("{error:?}").into());
                self.stage.set(Stage::PermissionError);
                self.error.set(Some(tr!("Microphone access was denied. Enable it in your system settings and try again.")));
                return;
            }
            self.elapsed_ms.set(0.0);
            self.amplitudes.set(Rc::default());
            let started_at = now();
            let sampled_at = std::cell::Cell::new(0.0);
            self.recording.set(Some(Frame::each(move |now| {
                self.elapsed_ms.set(now - started_at);
                if now - sampled_at.get() >= SAMPLE_INTERVAL_MS {
                    sampled_at.set(now);
                    let mut bars = self.amplitudes.get();
                    let kept = Rc::make_mut(&mut bars);
                    kept.drain(..(kept.len() + 1).saturating_sub(MAX_LIVE_BARS));
                    kept.push(relay_clips::level());
                    self.amplitudes.set(bars);
                }
                true
            })));
            self.stage.set(Stage::Recording);
        });
    }

    fn stop(self) {
        if self.recording.take().is_none() {
            return;
        }
        let context = self.context.get().or_else(|| AudioContext::new().ok());
        self.context.set(context.clone());
        spawn(async move {
            let decoded = match (relay_clips::stop().await, context) {
                (Ok(taken), Some(context)) => decode(context, taken.url).await,
                (Err(error), _) => Err(format!("{error:?}").into()),
                (_, None) => Err("AudioContext is unavailable".into()),
            };
            if !self.is_open.get() {
                return;
            }
            match decoded {
                Ok(sound) => {
                    let peaks = Rc::new(compute_peaks(&sound, PEAK_BIN_COUNT));
                    self.selection.set(AudioSelection { start: 0.0, end: sound.duration() });
                    self.take.set(Some(Take { sound, peaks }));
                    self.stage.set(Stage::Reviewing);
                }
                Err(error) => {
                    web::console::warn_2(&"Failed to decode recorded audio".into(), &error);
                    show_error(tr!("Recording failed. Try again."));
                    self.stage.set(Stage::Idle);
                }
            }
        });
    }

    fn restart(self) {
        self.stop_playback();
        self.take.set(None);
        self.amplitudes.set(Rc::default());
        self.elapsed_ms.set(0.0);
        self.stage.set(Stage::Idle);
        self.start();
    }

    fn stop_playback(self) {
        drop(self.playback.take());
        self.is_playing.set(false);
        self.playhead.set(None);
    }

    fn start_playback(self) -> Result<(), JsValue> {
        let (Some(context), Some(take)) = (self.context.get(), self.take.get()) else { return Ok(()) };
        self.stop_playback();
        let AudioSelection { start, end } = self.selection.get();
        let node = context.create_buffer_source()?;
        node.set_buffer(Some(&take.sound));
        node.connect_with_audio_node(&context.destination())?;
        let started_at = context.current_time();
        node.start_with_when_and_grain_offset_and_grain_duration(0.0, start, (end - start).max(0.001))?;
        let ended = Listener::new(&node, "ended", move |_: web::Event| self.stop_playback());
        let frame = Frame::each(move |_| {
            let next = start + context.current_time() - started_at;
            let goes_on = next < self.selection.get().end;
            if goes_on {
                self.playhead.set(Some(next));
            } else {
                self.stop_playback();
            }
            goes_on
        });
        self.playback.set(Some(Playback { node, _ended: ended, _frame: frame }));
        self.is_playing.set(true);
        self.playhead.set(Some(start));
        Ok(())
    }

    fn toggle_playback(self) {
        if self.is_playing.get() {
            self.stop_playback();
        } else if let Err(error) = self.start_playback() {
            web::console::warn_2(&"Failed to start playback".into(), &error);
            self.stop_playback();
        }
    }

    fn select(self, next: AudioSelection) {
        self.stop_playback();
        self.selection.set(next);
        self.error.set(None);
    }

    fn send(self) {
        if self.take.with(Option::is_none) || self.is_sent.get() {
            return;
        }
        let AudioSelection { start, end } = self.selection.get();
        if end - start < MIN_DURATION_SECONDS {
            let seconds =
                time::local_number(MIN_DURATION_SECONDS, &get_formatting_locale(), r#"{"maximumFractionDigits":1}"#);
            self.error.set(Some(tr!("Selection must be at least {seconds}s.", seconds = &seconds)));
            return;
        }
        self.is_sent.set(true);
        self.stop_playback();
        let channel_id = self.channel_id;
        spawn(async move {
            if let Err(error) = relay_clips::send(channel_id, start, end).await {
                web::console::error_2(&"Failed to send voice message".into(), &format!("{error:?}").into());
                show_error(tr!("Unable to send voice message. Try again."));
            }
        });
        close();
    }

    /// A take that was not sent is dropped; one being sent stays until the core is done with it.
    fn dispose(self) {
        self.is_open.set(false);
        if self.recording.take().is_some() {
            // Dropping the take alone would leave the microphone open.
            spawn(async { drop(relay_clips::stop().await) });
        }
        drop(self.playback.take());
        if !self.is_sent.get() {
            relay_clips::discard();
        }
        if let Some(context) = self.context.take() {
            let _ = context.close();
        }
    }
}

fn close() {
    modal_commands::pop_by_type::<VoiceMessageComposerModal>();
}

fn footer_action(recorder: Recorder, can_send: bool) -> Node {
    let size = rem_from_px(14.0);
    match recorder.stage.get() {
        Stage::Idle => Node::Empty,
        Stage::Recording => jsx! {
            <Button variant={ButtonVariant::Primary} onClick={move || recorder.stop()} data-flx="voice.voice-message-composer-modal.stop-button">
                <span className={styles::buttonInner} data-flx="voice.voice-message-composer-modal.button-inner--3">
                    <StopIcon size={size} data-flx="voice.voice-message-composer-modal.stop-icon" />
                    {tr!("Stop")}
                </span>
            </Button>
        },
        Stage::Reviewing => jsx! {
            <Button variant={ButtonVariant::Primary} onClick={move || recorder.send()} disabled={!can_send}
                data-flx="voice.voice-message-composer-modal.send-button">
                <span className={styles::buttonInner} data-flx="voice.voice-message-composer-modal.button-inner--4">
                    <PaperPlaneRightIcon size={size} data-flx="voice.voice-message-composer-modal.paper-plane-right-icon" />
                    {tr!("Send")}
                </span>
            </Button>
        },
        Stage::PermissionError => jsx! {
            <Button variant={ButtonVariant::Primary} onClick={move || recorder.start()} data-flx="voice.voice-message-composer-modal.retry-button">
                <span className={styles::buttonInner} data-flx="voice.voice-message-composer-modal.button-inner--5">
                    <MicrophoneIcon size={size} data-flx="voice.voice-message-composer-modal.microphone-icon" />
                    {tr!("Start recording")}
                </span>
            </Button>
        },
    }
}

fn live(recorder: Recorder, is_recording: bool) -> Node {
    jsx! {
        <>
            <LiveRecordingWaveform amplitudes={recorder.amplitudes.get()} />
            {is_recording.then(|| jsx! {
                <div className={styles::meta} data-flx="voice.voice-message-composer-modal.recording-meta">
                    <span className={styles::recordingStatus} data-flx="voice.voice-message-composer-modal.recording-status">
                        <Trans>{tr!("Recording")}</Trans>
                    </span>
                    <span data-flx="voice.voice-message-composer-modal.span">{format_elapsed_ms(recorder.elapsed_ms.get())}</span>
                </div>
            })}
        </>
    }
}

fn review(recorder: Recorder, take: Take) -> Node {
    let size = rem_from_px(14.0);
    let selection = recorder.selection.get();
    let duration = take.sound.duration();
    let is_playing = recorder.is_playing.get();
    jsx! {
        <>
            <AudioWaveform peaks={take.peaks} duration={duration} selection={selection} min_selection={MIN_DURATION_SECONDS}
                max_selection={duration} playhead={recorder.playhead.get()}
                on_selection_change={move |next: AudioSelection| recorder.select(next)}
                data-flx="voice.voice-message-composer-modal.waveform" />
            <div className={styles::meta} data-flx="voice.voice-message-composer-modal.meta">
                <span data-flx="voice.voice-message-composer-modal.span--2">
                    <Trans>{tr!("Selection: {length}", length = &format_seconds((selection.end - selection.start).max(0.0)))}</Trans>
                </span>
                <span data-flx="voice.voice-message-composer-modal.span--3">
                    {format!("{} → {}", format_seconds(selection.start), format_seconds(selection.end))}
                </span>
            </div>
            <div className={styles::controls} data-flx="voice.voice-message-composer-modal.controls">
                <Button variant={ButtonVariant::Secondary} small={true} onClick={move || recorder.toggle_playback()}
                    data-flx="voice.voice-message-composer-modal.play-button">
                    <span className={styles::buttonInner} data-flx="voice.voice-message-composer-modal.button-inner">
                        {if is_playing {
                            jsx! { <PauseIcon size={size.clone()} data-flx="voice.voice-message-composer-modal.pause-icon" /> }
                        } else {
                            jsx! { <PlayIcon size={size.clone()} data-flx="voice.voice-message-composer-modal.play-icon" /> }
                        }}
                        <flx-i18n data-flx="voice.voice-message-composer-modal.flx-i18n">
                            {if is_playing { tr!("Pause") } else { tr!("Play") }}
                        </flx-i18n>
                    </span>
                </Button>
                <Button variant={ButtonVariant::Secondary} small={true} onClick={move || recorder.restart()}
                    data-flx="voice.voice-message-composer-modal.redo-button">
                    <span className={styles::buttonInner} data-flx="voice.voice-message-composer-modal.button-inner--2">
                        <ArrowCounterClockwiseIcon size={size} weight={icons::Weight::Bold}
                            data-flx="voice.voice-message-composer-modal.arrow-counter-clockwise-icon" />
                        {tr!("Re-record")}
                    </span>
                </Button>
            </div>
            {recorder.error.get().map(|error| jsx! {
                <p className={styles::errorText} data-flx="voice.voice-message-composer-modal.review-error">{error}</p>
            })}
        </>
    }
}

#[component]
pub fn VoiceMessageComposerModal(channel_id: Id) -> Node {
    let recorder = Recorder {
        channel_id,
        stage: use_state(|| Stage::Idle),
        error: use_state(|| None),
        amplitudes: use_state(Rc::default),
        elapsed_ms: use_state(|| 0.0),
        take: use_state(|| None),
        selection: use_state(|| AudioSelection { start: 0.0, end: 0.0 }),
        playhead: use_state(|| None),
        is_playing: use_state(|| false),
        recording: use_ref(|| None),
        context: use_ref(|| None),
        playback: use_ref(|| None),
        is_open: use_ref(|| true),
        is_sent: use_ref(|| false),
    };
    use_effect((), move || {
        recorder.start();
        Cleanup::new(move || recorder.dispose())
    });
    let stage = recorder.stage.get();
    let selection = recorder.selection.get();
    let hint = if stage == Stage::Reviewing {
        tr!("Drag the handles to trim, then press Send.")
    } else {
        tr!("Speak now. Press Stop when you are done, and you can trim the recording afterwards.")
    };
    let refused = recorder.error.get().filter(|_| stage == Stage::PermissionError);
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} data-flx="voice.voice-message-composer-modal.modal-root">
            <modal::Header title={tr!("Voice message")} on_close={|()| close()} data-flx="voice.voice-message-composer-modal.modal-header" />
            <modal::Content data-flx="voice.voice-message-composer-modal.modal-content">
                <div className={styles::body} data-flx="voice.voice-message-composer-modal.body">
                    <p className={styles::helpText} data-flx="voice.voice-message-composer-modal.help-text">{hint}</p>
                    {refused.map(|error| jsx! {
                        <p className={styles::errorText} data-flx="voice.voice-message-composer-modal.permission-error">{error}</p>
                    })}
                    {matches!(stage, Stage::Idle | Stage::Recording).then(|| live(recorder, stage == Stage::Recording))}
                    {recorder.take.get().filter(|_| stage == Stage::Reviewing).map(|take| review(recorder, take))}
                </div>
            </modal::Content>
            <modal::Footer data-flx="voice.voice-message-composer-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={|| close()} data-flx="voice.voice-message-composer-modal.cancel-button">
                    {tr!("Cancel")}
                </Button>
                {footer_action(recorder, selection.end - selection.start >= MIN_DURATION_SECONDS)}
            </modal::Footer>
        </modal::Root>
    }
}

pub fn open_voice_message_composer_modal(channel_id: Id) {
    modal_commands::push(move || jsx! { <VoiceMessageComposerModal channel_id={channel_id} /> });
}

#[cfg(test)]
mod tests {
    use super::format_elapsed_ms;

    #[test]
    fn elapsed_time_shows_tenths() {
        assert_eq!(format_elapsed_ms(-5.0), "0:00.0");
        assert_eq!(format_elapsed_ms(65_290.0), "1:05.2");
        assert_eq!(format_elapsed_ms(600_999.0), "10:00.9");
    }
}
