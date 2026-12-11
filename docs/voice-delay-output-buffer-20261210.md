# Voice delay: the Windows output buffer, and what else was checked, 2026-12-10

A second pass over voice delay, beside `docs/voice-delay-handoff-20261210.md`
(PR 19). The rule for this pass: only cuts that cost nothing in sound quality
or robustness, and noise suppression is not touched.

Every number is marked **measured** (on a real PC, described below),
**code** (read from this repository) or **estimate**. There is still no
physical microphone-to-ear measurement of Relay.

## 1. Found and built: Relay kept the whole output buffer filled

### What happens

`windows_audio.rs` opens the speakers in shared mode with `IAudioClient3` and
the smallest period. Before starting, it filled the whole endpoint buffer with
silence, and at every device event it topped the buffer up to full again.
That is the usual way to write a WASAPI render loop. But Windows only takes
one period per pass. Whatever else is in the buffer is sound that is already
final and simply waits its turn.

### Measured

A small program (`wasapi-probe`, kept in the project files, not in this
repository) opened the default output exactly as Relay does and played only
silence, 15 s per run. PC "Ben", Scarlett Solo USB, 44.1 kHz, 2 channels.
No microphone was opened.

| | period | buffer | queued before each refill | written minus device position, median |
| --- | ---: | ---: | ---: | ---: |
| full buffer (Relay until now) | 309 frames, 7.007 ms | 678 frames, 15.374 ms | 369 frames, 8.367 ms | 30.3 ms |
| one period queued | same | same | 0 | 20.9 ms |
| two periods queued | same | same | 309 frames, 7.007 ms | 27.9 ms |
| full buffer, every core busy | same | same | 369 frames | 29.2 ms |
| one period queued, every core busy | same | same | 0 | 20.8 ms |

"Written minus device position" is the number of frames handed to Windows
minus the position `IAudioClock` reports as playing, right after a refill. It
is Windows' own account of how much sound is still on its way out.

- Keeping one period queued instead of the full buffer: **9.4 ms less**
  (measured, by Windows' position clock), 8.4 ms by buffer arithmetic.
- In every run Windows took exactly one period (309 frames) per event, and the
  event interval never exceeded 8.3 ms (median 7.0 ms), also with every core
  busy. No run found the buffer short. (The last run printed 0.2 periods; the
  method is only exact to about one period.)
- Even with one period queued, Windows and the USB driver still report about
  14 ms beyond that period. That part belongs to shared mode and the driver.
  Exclusive mode would remove some of it, but it silences every other app, so
  it is not an option.

A device with a 10 ms period most likely has the same shape (a buffer of two
periods and a little): about 10 to 12 ms to gain there. That is an estimate;
it has only been measured on the Scarlett.

### The change

`output_fill.rs` decides, at each device event, how much to write:

- **Full** (bit for bit what Relay did before): top up to the whole buffer.
- **Short** (new setting, on by default since 11 Dec 2026): keep one period
  queued, and never less than 2.5 ms (so three periods on a device with 1 ms
  periods).
- If Windows ever takes a pass before Relay has refilled (the next event finds
  the last write still queued), the short fill adds one period of silence and
  keeps that much more queued, up to the full buffer. A PC that cannot keep up
  ends where it was before.
- What was learned is kept for later streams (`OutputFill::resume`) until
  Relay is restarted, the output device is changed or the setting is switched
  off and on. So a PC that needs more queued has one missed pass, not one at
  the start of every call.

Setting: **Voice & Video → Advanced audio and voice connections → Keep less
sound waiting in the Windows output buffer** (`AudioSettings::short_output_buffer`).
It is on for new profiles and for profiles saved before it existed; a profile
that switches it off keeps that. It needs "Use the
shortest supported Windows audio period", because only that path
(`windows_audio.rs`) controls the buffer; the compatibility driver (cpal) is
unchanged. Troubleshooting shows how much is kept filled during a call.

### Why it is safe

- The samples are the same. Only how long they wait changes.
- With the full buffer, the output thread may be 15 ms late before Windows
  runs dry; with one period, 7 ms. But the output thread is not the weakest
  link in the playback chain: the playback queue in front of it runs on a
  reserve of 2.5 to 5 ms (`voice_output::reserve_samples`) and is fed by the
  voice worker, which has a lower priority class ("Audio") than the output
  thread ("Pro Audio"). One period, with the 2.5 ms floor, is never less than
  that reserve.
- If it does go wrong once, the fill grows and stays grown, also in later
  calls, until Relay is restarted.

### What is not yet known

Fifteen-second runs on one PC are not a long call on many PCs, and nobody
has listened to a real call with the short fill yet.

### Default

Since 11 Dec 2026 the short fill is on by default (the project owner's decision). It is
on for existing profiles too, for three reasons: the samples are the same, so
nobody's sound changes; a PC that cannot keep up grows back to the full
buffer by itself; and the checkbox switches it off for good. On the real
device the test below ran both fills for 10 s each (10 Dec, Scarlett Solo):
the short fill kept 309 frames (7.006 ms) queued against 678 (15.374 ms),
with the same amount queued at the start and at the end.

Tests: `output_fill::tests` (12, the policy), `audio_settings::tests::
the_short_output_buffer_is_on_unless_switched_off_and_is_saved`, and the ignored
real-device test `windows_audio::tests::
actual_short_fill_keeps_less_queued_than_the_full_fill_without_missed_passes`
(silent, speakers only):

```
cargo test -p relay-client --bin relay actual_short_fill -- --ignored --nocapture
```

## 2. Found, not a code change: the Scarlett runs at 44.1 kHz on "Ben"

Measured by the same probe: both the output and the microphone endpoint of
the Scarlett Solo are set to 44 100 Hz (default period 441 frames, minimum
309, step 1). Relay works at 48 kHz, so the microphone is resampled on the
way in and the speakers on the way out. The microphone resampler's filter
costs 0.73 ms (code: 32 of 64 taps at 44.1 kHz) and is skipped entirely at
48 kHz. Setting the device to 48 000 Hz in Windows (Sound settings → the
device → Format) removes that and one resampling step in each direction. The
Scarlett supports 48 kHz natively.

## 3. Checked, nothing to gain

All from code.

| place | finding |
| --- | --- |
| capture callback to worker | The callback signals the worker through an event; the worker drains a backlog without waiting. No standing queue. |
| worker wake-ups | One wait on the capture event, the socket event and a high-resolution timer. No fixed sleep on the voice path. |
| send | Encode, seal and `send_to` in the same worker pass that finished the block. |
| server | `relay-server/src/voice.rs` `run_udp`: receive, check, reseal, `try_send_to`, in the same task. No queue, no tick. |
| receive leveling, output limiter, voice chain | Gains only, no lookahead. |
| playback resampler | 0.67 ms filter (32 of 64 taps). Needed for clock matching; a shorter filter would cost quality. |
| packet priority | The qWAVE voice flow is on by default, for the server address. Packets on the direct route (off by default) go to another address and are not in the flow. Worth fixing if the direct route becomes default; no delay to gain on a wired network. |

## 4. Larger options, not built

### Hand whole packets to the output (estimate: half an output period)

Today the worker meters decoded sound into the playback queue in 2.5 ms
quanta, in real time, and the device takes a whole period at once. A period's
worth must therefore already be in the queue when the device asks, plus the
reserve: every sample waits one device period plus 2.5 to 5 ms before it
reaches the device (simulated with the real `voice_output.rs`: 15.2 ms on a
10 ms device, 12.0 ms on the Scarlett's 7 ms, 5.0 ms on a 2.5 ms device).

A decoded packet's samples all exist at once. If the output could take them
when the device asks (as WebRTC does: the device callback pulls from the
jitter buffer), a packet would wait only until the next device callback: half
a period on average instead of a whole one. Estimated gain: about 5 ms on a
10 ms device, 3.5 ms on the Scarlett, 1.3 ms on a 2.5 ms device, with the same
reserve as today.

It is not a small change. `Speaker` (`voice_jitter.rs`) is driven by
wall-clock deadlines per 2.5 ms quantum, several talkers are mixed on that
grid, and the playback clock controller assumes paced input. It needs its own
design and simulation, together with whoever owns `voice_jitter.rs` (PR 19).

### Open the gate one block earlier (changes the gate, so not in the safe group)

RNNoise returns each block one block late, and its voice probability already
covers the newest block. The gate could use that to send the block before the
speech start on time, instead of sending it late as retained history, which
would remove the 10 ms from the first syllable on (PR 19's catch-up removes it
after 30 to 120 ms). But a wrong guess sends 10 ms of quiet background, and it
changes when the gate opens. It needs the audio bench and a listening test.
