# Voice delay: where it is now and how to cut it, handoff, 2026-12-10

Status (10 Dec, evening): options 1 and 3 are built in the same pull request
as this file, both off for calls until measured:

- Option 1: `voice_accelerate.rs` and `Speaker::catch_up` in
  `voice_jitter.rs`, switch **Catch up after the beginning of words** (off by
  default). In simulation the sentence is back on its no-history timing within
  30-60 ms (10 ms packets) or 80-120 ms (20 ms packets), with no gaps and the
  history plus 10 ms of onset bit-identical. Listening files:
  `RELAY_LISTEN_WAV=<48 kHz 16-bit wav> cargo test -p relay-client --bin relay write_catch_up_listening_files -- --ignored --nocapture`.
- Option 3: `aligned_period` and `Stream::input_aligned` in
  `windows_audio.rs`, used only by the loopback test so far:
  `cargo test -p relay-client --bin relay loopback_compares_todays_and_aligned_capture_periods -- --ignored --nocapture`.

One thing the plan below missed: after a cut the decoded audio no longer
ends on a 2.5 ms mixer quantum, so `render_quantum` now decodes the next frame
as of the moment the previous one runs out instead of padding the quantum
with zeros.

Owner's constraints (Benjamin, 10 Dec 2026):

- Noise suppression stays on.
- **Keep the beginning of words** stays on.
- Sound quality must stay top level.
- Goal: voice that is clearly faster than Discord.

Every number below is marked as **code** (read from this repository),
**simulated** (Relay's real receive code on a simulated clock, see the
appendix), **source** (a public page, linked) or **estimate** (my judgement).
Nothing here is a physical microphone-to-ear measurement. None exists for
Relay yet.

## 1. The delay budget today

Default settings, 10 ms packets, steady network, one way.

| stage | delay | kind | where |
| --- | ---: | --- | --- |
| packet fills (oldest sample waits for the newest) | 10 ms | code | `audio_settings.rs` `packet_samples` |
| noise suppression, RNNoise | 10 ms | code, bench 9.96 ms | `docs/send-delay-budget-20261028.md` |
| Keep the beginning of words | 10 ms, **for the whole talkspurt** | code + simulated | `voice_preroll.rs`, see section 2 |
| voice chain (PR 10) | 0 ms | code | `voice_chain.rs` |
| Opus LowDelay lookahead | 2.5 ms (6.5 ms while loss recovery is on) | code | `make_voice_encoder_with_recovery` |
| network | half the round trip, per leg | varies | |
| receive buffer, steady route | 0 to 1.5 ms after arrival | simulated | `voice_jitter.rs` |
| playback reserve + resampler filter | 5.7 ms | code | `voice_output.rs` |
| **inside Relay, total** | **about 38 ms** | | |
| microphone device period | 10 ms Windows default, 7 ms on a Scarlett Solo | measured earlier | `docs/send-delay-budget-20261028.md` |
| speaker device period | up to 10 ms | code | `voice_output::reserve_samples` |
| period misalignment (7 ms period vs 10 ms block) | 3 ms mean, 6 ms worst | measured earlier | same doc |
| USB / Bluetooth hardware | unknown | not measured | |

Two corrections to what I first told Benjamin in the thread:

- The adaptive receive target of "10 ms" is a ceiling, not a wait. With 10 ms
  packets one queued packet is enough to start, so on a steady route playout
  begins 0 to 1.5 ms after arrival (simulated). Lowering the floor to 5 ms
  gains nothing. That idea is dropped.
- Keep the beginning of words is not a one-off cost at the start of a
  sentence. It keeps the whole talkspurt 10 ms late (section 2).

## 2. Why Keep the beginning of words costs 10 ms for the whole sentence

When the gate opens, `SpeechPreroll::stage` returns the retained 10 ms block
plus the current block. `media.rs` (around line 5020) encodes them as two
packets and sends them back to back; the first carries the restart flag. The
receiver plays the retained block first, so the current block, and every block
after it, plays 10 ms later than it would have without the history.

The receiver can only win those 10 ms back through its quiet skip
(`voice_jitter.rs`, the `shrink` branch in `render`): it drops one decoded
10 ms frame that is `near_silence` (every sample below 0.001 and mean power
below 1e-8) while the queue stands above target. Inside a talkspurt the gate
is still open between words, and noise-suppressed pauses are rarely that
quiet, so in practice the 10 ms is only recovered when the talkspurt ends.

Simulated (appendix): history off, every block plays 6.5 ms after its capture
completes. History on, every block plays 16.5 ms after, for the whole 1.5 s
sentence. It came back to 6.5 ms only after a full second of digital silence.

## 3. Relay against Discord

| | Relay | Discord | kind for the Discord column |
| --- | ---: | ---: | --- |
| packet | 10 ms | 20 ms | estimate (common Opus default; Discord's docs don't state it) |
| noise suppression | 10 ms (RNNoise) | 15 to 25 ms (Krisp) | source: [forasoft on Krisp/RNNoise](https://www.forasoft.com/learn/ai-for-video-engineering/articles-ai/real-time-noise-suppression-krisp-rnnoise-deepfilternet) |
| codec lookahead | 2.5 ms | about 6.5 ms | estimate (Opus VoIP mode) |
| receive buffer | 0 to 1.5 ms steady | 20 to 60 ms | estimate (WebRTC NetEq-style engine, [webrtchacks](https://webrtchacks.com/how-webrtcs-neteq-jitter-buffer-provides-smooth-audio/)) |
| inside the app | about 38 ms | about 70 to 120 ms | estimate |

I found no public Discord measurement with a described method. One article
gives Discord 30 to 60 ms and Mumble 10 to 30 ms
([virola.io](https://virola.io/articles/top-gaming-voice-chat-apps-ranked-by-latency-and-quality))
without saying how. Mumble reports 40 to 50 ms mouth to ear as its best
repeatable result ([mumble.info](https://www.mumble.info/blog/oh-no-weve-made-a-buzzword/)).
To claim "faster than Discord" we need our own measurement (section 7).

## 4. Options within the constraints, best first

| # | change | gain | cost | kind |
| --- | --- | ---: | --- | --- |
| 1 | receiver catches up after the speech start (section 5) | up to 10 ms for all but the first ~100 ms of each sentence | DSP work; must pass a listening test | estimate |
| 2 | a noise suppressor with less than 10 ms delay | 5 to 10 ms | research; every model already in the repo is slower (20 ms or more) | estimate |
| 3 | ask the device for a period that divides 10 ms (section 6) | about 3 ms on a 7 ms device | Windows may hold more per longer period; needs measurement | estimate |
| 4 | direct route for two-person calls (exists, off by default) | 0 on a LAN, more the further away the server is | shares IP addresses | estimate |

## 5. Option 1 in detail: catch up after the speech start

### Goal

Keep the retained 10 ms of speech start exactly as it is today (the consonant
is the reason it exists), then remove 10 ms from the following voiced speech
without an audible change, so the rest of the sentence plays as early as it
would without the history.

### Approach: pitch-period removal on the receiver

Remove whole pitch periods from steady voiced frames, the same principle as
WebRTC NetEq's "accelerate" operation. In a vowel, consecutive pitch periods
are nearly identical, so cutting one out and cross-fading the seam shortens the
audio without changing pitch or timbre. A pitch period is 2.5 to 15 ms, so 10
ms is usually recovered in one to four cuts over roughly 40 to 150 ms of
speech.

Receiver only. Senders, the wire format and older clients are unaffected, and
a newer receiver also catches up on audio from an older sender.

### When to cut

All of these must hold for a frame:

1. Adaptive receive timing is on (`Speaker::adaptation` is `Some`). Manual
   latency choices are left alone.
2. The queue stands above target: `actual_delay_us` is at least one frame
   above `policy.target_ms()`, or `QueueFloor::standing()` is above the target
   in packets. Both already exist and drive the quiet skip. After a speech
   start with history this is true from the first frame, because two packets
   arrived at once.
3. At least 20 ms of the talkspurt have played. Never touch the retained block
   or the onset frame: that is the consonant the feature protects.
4. The frame is voiced: normalised autocorrelation at the best lag in the
   2.5 to 15 ms range is at least 0.9 (NetEq uses a similar threshold).
   Unvoiced, noisy or transient frames are played unchanged.
5. No loss handling is active in this frame (`self.missing == 0`, not a
   concealed, recovered or copied frame).
6. At most one cut per 20 ms of played audio, and never more in total than the
   measured excess (normally 480 samples per talkspurt).

If no frame qualifies, nothing changes and the existing quiet skip still
recovers the excess at the next silence, exactly as today.

### The cut

For a decoded frame `x` of `n` samples (480 at 10 ms packets; use the decoded
frame plus the start of `pending_pcm` when the best lag needs more than one
frame):

1. Find the lag `T` in 120..720 samples that maximises normalised correlation
   between `x[i]` and `x[i+T]` over a window of at least `T` samples. A coarse
   search at 4 kHz followed by a fine search around the peak at 48 kHz keeps it
   cheap (well under 1 % of a core; estimate).
2. Cross-fade over `T` samples: `y[i] = x[i] * (1 - w[i]) + x[i + T] * w[i]`
   with a raised-cosine `w` from 0 to 1, then copy `x[2T..]` after it. The
   frame is now `n - T` samples long.
3. If `T` would overshoot the remaining excess by more than half a period,
   skip the cut and try the next frame. Never stretch to make up for
   overshoot.

### Code changes, by file

**`voice_jitter.rs`**

- `render()` today always fills exactly `frame_samples`. Change it to return
  the number of samples produced (`Option<usize>` or a small struct) so a
  shortened frame can be returned. `render_quantum()` already buffers through
  `pending_pcm`, so it only needs to extend by the returned length.
- `next_deadline` today advances by one whole `frame_time`. After a cut it
  must advance by the played duration (`(n - T) / 48` ms), otherwise the mixer
  asks for the next frame before its deadline, `render()` returns false and
  the listener hears a gap. This is the easiest thing to get wrong.
- After a cut, reduce `actual_delay_us` by `T` samples' worth and call a
  sample-level variant of `QueueFloor::removed_one()`, so the quiet skip and
  the hold logic see the new depth and don't fight the cut.
- Add `JitterStats::accelerated_samples` so the Debugging page and the
  network bench report it next to `quiet_skips`.
- New small module, for example `voice_accelerate.rs`, holding the pitch
  search and the cross-fade as pure functions on `&[f32]`, so they can be
  tested without a decoder.

**`audio_settings.rs` and `delay_estimate.rs`**

- `voice_delay_budget().speech_start_ms` stays 10 ms (it is real for the start
  of each sentence). The label should say it applies to the first ~100 ms of a
  sentence when catch-up is on, so the settings page doesn't overstate the
  steady delay.

**Settings**

- Default on only after the listening test below. Until then, an Advanced
  switch "Catch up after the beginning of words", off by default, saved in
  `AudioSettings` with `#[serde(default)]` so old profiles load unchanged.
- It is a receive setting: it changes what this listener hears, never what
  others hear.

### Tests to add (`voice_jitter.rs` tests and the new module)

1. With history on, after 200 ms of voiced speech, every block plays within
   1.5 ms of where it plays with history off (use the appendix harness as the
   base).
2. The retained block and the first 20 ms after it are bit-identical to
   today's output.
3. White noise, a fricative-like signal and a click train are never cut.
4. Total rendered samples = sent samples minus `accelerated_samples`, and
   `accelerated_samples` never exceeds the measured excess.
5. No gap: the mixer gets audio at every deadline through a cut (the
   `next_deadline` item above).
6. The seam: the largest sample-to-sample step at a cut is no larger than the
   largest step in the uncut frame.
7. Every existing `voice_jitter::tests`, `adaptive_audio::tests` and
   `network_profiles` result is unchanged with the switch off, and with it on
   no profile renders fewer real (non-silent) samples than expected.
8. Cost: an ignored report test printing time per 10 ms frame in release.

### Listening test (before default on)

Play the audio bench corpus (`docs/audio-bench-baseline-20261028.md`) through
the receive path with the switch off and on, at 10 ms and 20 ms packets, and
compare blind. Male and female voices, fast speech, singing and laughter.
Accept only if nobody can pick the "on" version reliably.

### Fallback if the listening test fails

Lower the quiet skip's bar instead: allow dropping a 10 ms frame in a
between-word pause that is at least 40 dB below the talkspurt's running peak,
not only digitally silent frames. Simpler and no DSP, but it only works when
the speaker pauses, and it must not cut quiet word endings (the reason the
current bar is so strict). Gain: the same 10 ms, later in the sentence.

## 6. Option 3 in detail: a capture period that fits the 10 ms block

### What happens today

`windows_audio.rs` opens the microphone with `IAudioClient3` in shared mode
and asks for the smallest period the device allows: `period(min, fundamental,
max)` rounds `min` up to a multiple of `fundamental` (the step). On the
Scarlett Solo that is 336 frames, 7 ms (measured 28 Oct 2026, see
`docs/send-delay-budget-20261028.md`).

Relay's processing block is 10 ms (480 samples at 48 kHz), because RNNoise
works in 10 ms frames. A block is complete in the callback that delivers its
last sample. With a 7 ms period, callbacks land at 7, 14, 21, 28 ... ms, while
blocks end at 10, 20, 30 ... ms, so a finished block waits for the next
callback: 4, 1, 5, 2, 6, 3, 0 ms in turn, 3 ms on average, 6 ms at worst
(code: `send_delay_budget_for_capture`, period − gcd(period, 480)). A period
that divides 480 (2.5, 5, 10 ms, or 3.33, 6.67 ms at 48 kHz) has no such wait.

### The change

In `windows_audio.rs`, for capture streams at 48 kHz only, choose the period
like this:

1. List every allowed period: `min`, `min + step`, `min + 2·step` ... up to
   `max` (all multiples of `fundamental`, as today).
2. Prefer the **smallest allowed period that divides 480 frames**.
3. If none divides 480, keep today's choice (the minimum).

Examples (step sizes are illustrative; the real ones are in the
`WASAPI capture:` log line as "step"):

| device | min | step | today | proposed | misalignment |
| --- | ---: | ---: | ---: | ---: | --- |
| typical onboard | 10 ms | 10 ms | 10 ms | 10 ms | 0 → 0 |
| low-latency driver | 2.5 ms | 0.5 ms | 2.5 ms | 2.5 ms | 0 → 0 |
| Scarlett Solo, if step divides 3 ms | 7 ms | ≤ 3 ms | 7 ms | 10 ms (the only divisor of 480 frames above 7 ms) | 3 mean / 6 worst → 0 |
| Scarlett Solo, if step is 7 ms | 7 ms | 7 ms | 7 ms | 7 ms (no divisor reachable) | unchanged |

Devices that run at 44.1 kHz or another rate are resampled to 48 kHz and never
line up with the block (`send_delay_budget_for_capture` already counts a full
period for them), so they keep today's choice.

The output side is left alone: `voice_output.rs` already matches its reserve
to the measured output period (2.5 to 5 ms) and plays from a clock-matched
queue, so its period does not have the same block wait.

### Why it needs a measurement first

The block wait is only half of the story. A longer period can also mean
Windows and the driver hold each sample longer before the first callback,
and `GetStreamLatency` can't be trusted for that (the Scarlett reports 0).
Going from 7 to 10 ms saves the 3 ms mean block wait but might add up to
3 ms of device buffering. Only a physical loopback measurement settles which
is faster, and the answer can differ per device.

### Measurement (one PC, no call)

Add an ignored test next to
`actual_shared_streams_report_period_and_callback_interval` in
`windows_audio.rs`:

1. Open the default output and input through the same code path the call
   uses, once with today's period and once with the proposed one.
2. Play a click (a 1 ms burst) every 250 ms through the output, with the
   microphone close to the speaker or a cable from line out to line in.
3. Record the input and find each click by cross-correlating against the sent
   burst. The offset between when the click was written and when Relay's
   capture block containing it was complete is the device round trip.
4. 40 clicks per setting. Print median and 95th percentile for both periods,
   plus the periods actually negotiated.

The change is worth shipping for a device when the proposed period's median is
lower. If it is lower on some devices and higher on others, make the choice
per device: measure once in the audio setup wizard (`audio_setup.rs`) and save
the better period with the device name.

### Tests

- Unit test for the period chooser: the table above, plus `min > max`,
  `step = 0`, a device whose minimum already divides 480, and a non-48 kHz
  device (unchanged).
- `send_delay_budget_for_capture` with the new period shows 0 ms capture wait
  where expected.
- The existing `capture_at_48khz_completes_each_10ms_block_in_the_callback_that_delivers_it`
  passes for 2.5, 5 and 10 ms periods.

### What it is worth

About 3 ms on average on devices like the Scarlett Solo (6 ms in the worst
block), 0 on devices that already run at 10 ms or a divisor of it (estimate).
Small, but free in quality: the audio itself is identical.

## 7. Measuring against Discord

A two-PC acoustic loopback: PC A plays a short click train through a speaker
next to PC B's microphone; PC B is in a call with PC A; a recorder (or PC A's
own second input) records both the direct click and the click coming back out
of A's headphones. The delay is the offset between them, found by
cross-correlating the envelopes. Run the same setup with Relay and with
Discord, same PCs, same headsets, same network, 30 clicks each, report median
and 95th percentile. This is the only way to say "faster than Discord" with a
number. It could later become a built-in Relay test, but the external version
needs no code.

## Appendix: the simulation

A scratch crate that compiles `adaptive_audio.rs`, `arrival_delay.rs`,
`voice_jitter.rs` and `voice_jitter/redundancy.rs` with `#[path]`, links the
real `opus` crate (needs `cmake` on Linux), and drives `Speaker` on a
simulated clock: 10 ms LowDelay Opus packets, 5 ms one-way network with no
jitter, the mixer pulling 2.5 ms quanta, adaptive timing on with the factory
10 ms setting. A speech start with history is modelled as the retained block
and the current block arriving together, the first with the restart flag, as
`media.rs` sends them. A test-only accessor exposed `last_packet_played` to
time when each source block started playing.

Results, milliseconds from a block's capture completing to its playout:

| block | history off | history on |
| --- | ---: | ---: |
| onset | 5.0 | 15.0 |
| 10 ms to 1.5 s into the sentence | 6.5 | 16.5 |
| after 1 s of digital silence mid-sentence | 6.5 | 6.5 (one quiet skip) |

Not modelled: devices, the network's jitter, CPU scheduling. This is how the
receive code behaves, not a physical measurement.
