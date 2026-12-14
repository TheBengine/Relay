# Loss recovery for 2.5 and 5 ms packets — 14 December 2026

New profiles send 2.5 ms packets at 128 kbit/s. Until now neither Opus FEC nor Relay's packet copies worked below 10 ms (`LossRecovery::active` needs 480 samples), so "Automatic" did nothing for them. This change gives short packets their own recovery and makes the automatic receive buffer the default for new and reset profiles.

**Simulation only.** Every figure below comes from the network simulation in `crates/relay-client/src/voice_jitter.rs` (`network_profiles::run`): the real Opus encoder and decoder, Relay's real receive buffer and copy framing, the audio bench's synthetic talker, fixed seeds. Nothing here is a physical listening test or a call between two PCs. Those are still to do.

## What ships

1. **Automatic receive buffer for new and reset profiles.** `AudioSettings::new_profile()` now sets `adaptive_jitter: true`. Each speaker has their own buffer: it starts at 10 ms, grows in 10 ms steps up to 80 ms only on late arrival, and steps back towards 10 ms after 5 s of steady arrival. Saved profiles keep what they stored, including a manual 10 ms choice. Tests: `new_profiles_start_with_the_maintainers_tuned_voice_settings`, `adaptive_audio::tests::*` (back to 10 ms), `one_speakers_uneven_link_never_delays_another_speaker`.
2. **Copies are the recovery below 10 ms.** `LossRecovery::copies`: with 2.5 and 5 ms packets each packet carries exact copies of the two frames before it (`redundancy::SHORT_PLAN`, distances 1 and 2, the frame and its copies share 1.5 times the bitrate). Automatic switches them on at more than 2 % measured loss, single or in runs, and off after a clean minute, like FEC. Always sends them from the first packet. Off never sends them. 10 and 20 ms packets are unchanged (FEC, plus copies on loss runs).
3. **Compatible listeners.** For short packets copies go out unless someone in the call has shown an older Relay (more than 150 packets without a capability note, `Peers::none_known_old`). A listener who never spoke counts as able: they cannot announce, these packets have no other recovery, and an older Relay decodes a padded packet bit for bit like the plain one (`an_older_relay_decodes_padded_packets_exactly_like_plain_ones`).
4. **The listener's report (one-sided loss).** The capability note now carries a loss report: for each person the client hears with measurable loss, a 32-bit hash of their user ID and the window's expected, lost and run-lost packet counts (12 bytes per person, at most 16). It is an entry with distance 0 after the copies, which a Relay without reports reads as the end of the list. A sender that finds itself in a fresh report (under 10 s old) adds it to its own incoming loss for both FEC and copies. Notes go out on every talkspurt start and every 50th packet, so only people who talk can report.
5. **Late copies raise the buffer for 5 ms packets.** With the 10 ms buffer a 5 ms frame plays about when the next packet arrives, so a copy one packet behind lands at the deadline. When a copy arrives just after its short frame was concealed, the receiver counts a late packet, which lifts the automatic buffer one 10 ms step. Loss alone still never raises it. 2.5 ms copies arrive within the 10 ms buffer and add no delay.
6. **No audio history across listeners.** Copy history is cleared on every talkspurt start, encoder restart, whisper target change and privacy change, as before; a membership change starts a new voice worker with new keys and an empty history. The report holds only loss figures.

## Why copies and not a switch to 10 ms with FEC

Both were measured on the same networks. The switch is modelled at its best: no restart, the listener keeps decoding across the change.

- **Concealment.** At 3 % random loss, 2.5 ms packets conceal 367.5 ms of 10 s today, 7.5 ms with copies and 175 ms with the switch. At 5 %: 565, 20 and 287.5 ms. With 5 ms packets: 325 → 25 (copies) or 180 ms (switch).
- **Delay.** With 2.5 ms packets copies add nothing (mean buffer 10.0 ms, send side 5.0 ms). The switch adds about 10 ms of packet and codec delay (15.2 ms) and 9 ms of buffer (18.9 ms). With 5 ms packets copies raise the buffer to 18.8 ms while loss lasts; the switch does the same and adds 8 ms on the send side.
- **Bandwidth.** Copies cost more: Opus payload 120 → 186 kbit/s with 2.5 ms packets (461 kbit/s on the wire, at least, against 396 without copies), within twice the setting while on. The switch sends less (178 kbit/s on the wire) because 10 ms packets carry less header.
- **FEC rebuilt nothing on 10 ms packets** in these runs (0 frames at 3 and 5 % loss). With a 10 ms buffer a 10 ms frame plays as soon as its own packet is due, so the next packet, which carries the FEC for it, has not arrived yet. FEC only helps once jitter has raised the buffer (the switch rows, at 18.9 ms, rebuild 15–28 frames). This is today's behaviour for 10 ms profiles and is not changed here.
- 1 % loss stays below the 2 % threshold, so nothing switches on there, at any packet length.

Copies d1+d2 at 1.5× ship because they conceal the most at no extra delay with 2.5 ms packets. One copy (d1) codes the new frame at a higher bitrate and sounds slightly cleaner (LSD 0.81 against 1.02 dB at 3 % loss) but leaves bursts of two or three uncovered (202.5 against 105 ms concealed on `burst_3x3`).

## Networks

All one-way 10 ms. `stable`: no jitter or loss. `jitter_20`: 0–20 ms extra delay per packet. `reorder_5`: 5 % of packets arrive just after their successor. `loss_1/3/5`: random single losses with 0–2 ms jitter. `burst_3x3`: 3 % loss in runs of three. One-sided: `loss_3` towards the listener, a clean way back (`clean_return`), with and without the listener's report.

Columns: *concealed* frames and ms are audio the decoder had to guess; *dropouts* are separate stretches of it; *rebuilt by FEC* and *played from copies* are frames recovered instead; *mean buffer* is the receive buffer while playing; *packet + codec* is the packet length plus the encoder lookahead; *LSD* is the audio bench's log-spectral distance of what was played (lower is better); *payload* is Opus bytes including copies and framing; *wire* adds 86 bytes per packet (IPv4/UDP, Relay's header, the audio header and one tag) as a lower bound. All at 128 kbit/s, 10 s of speech.

| network | packet | sender | lost packets | concealed frames | concealed ms | dropouts | rebuilt by FEC | played from copies | late | mean buffer ms | packet + codec ms | first sound ms | LSD dB | payload kbit/s | wire kbit/s (min) | recovery on at |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `stable` | 2.5 ms | today (nothing below 10 ms) | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 10.0 | 5.0 | 20 | 0.66 | 120 | 396 | never |
| `stable` | 2.5 ms | copies d1, 1.5x | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 10.0 | 5.0 | 20 | 0.66 | 120 | 396 | never |
| `stable` | 2.5 ms | copies d1+d2, 1.5x (ships) | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 10.0 | 5.0 | 20 | 0.66 | 120 | 396 | never |
| `stable` | 2.5 ms | copies d1+d2, 2x | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 10.0 | 5.0 | 20 | 0.66 | 120 | 396 | never |
| `stable` | 2.5 ms | switch to 10 ms + FEC | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 10.0 | 5.0 | 20 | 0.66 | 120 | 396 | never |
| `stable` | 5 ms | today (nothing below 10 ms) | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 10.0 | 7.5 | 20 | 0.66 | 119 | 256 | never |
| `stable` | 5 ms | copies d1, 1.5x | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 10.0 | 7.5 | 20 | 0.66 | 119 | 256 | never |
| `stable` | 5 ms | copies d1+d2, 1.5x (ships) | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 10.0 | 7.5 | 20 | 0.66 | 119 | 256 | never |
| `stable` | 5 ms | copies d1+d2, 2x | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 10.0 | 7.5 | 20 | 0.66 | 119 | 256 | never |
| `stable` | 5 ms | switch to 10 ms + FEC | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 10.0 | 7.5 | 20 | 0.66 | 119 | 256 | never |
| `stable` | 10 ms | today (FEC + copies on runs) | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 10.0 | 12.5 | 20 | 0.66 | 118 | 187 | never |
| `stable` | 20 ms | today (FEC + copies on runs) | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 20.0 | 22.5 | 30 | 0.64 | 119 | 153 | never |
| `jitter_20` | 2.5 ms | today (nothing below 10 ms) | 0 | 3 | 7.5 | 1 | 0 | 0 | 3 | 29.0 | 5.0 | 30 | 0.67 | 120 | 396 | never |
| `jitter_20` | 2.5 ms | copies d1, 1.5x | 0 | 3 | 7.5 | 1 | 0 | 0 | 3 | 29.0 | 5.0 | 30 | 0.67 | 120 | 396 | never |
| `jitter_20` | 2.5 ms | copies d1+d2, 1.5x (ships) | 0 | 3 | 7.5 | 1 | 0 | 0 | 3 | 29.0 | 5.0 | 30 | 0.67 | 120 | 396 | never |
| `jitter_20` | 2.5 ms | copies d1+d2, 2x | 0 | 3 | 7.5 | 1 | 0 | 0 | 3 | 29.0 | 5.0 | 30 | 0.67 | 120 | 396 | never |
| `jitter_20` | 2.5 ms | switch to 10 ms + FEC | 0 | 3 | 7.5 | 1 | 0 | 0 | 3 | 29.0 | 5.0 | 30 | 0.67 | 120 | 396 | never |
| `jitter_20` | 5 ms | today (nothing below 10 ms) | 0 | 3 | 15.0 | 1 | 0 | 0 | 3 | 29.0 | 7.5 | 30 | 0.67 | 119 | 256 | never |
| `jitter_20` | 5 ms | copies d1, 1.5x | 0 | 3 | 15.0 | 1 | 0 | 0 | 3 | 29.0 | 7.5 | 30 | 0.67 | 119 | 256 | never |
| `jitter_20` | 5 ms | copies d1+d2, 1.5x (ships) | 0 | 3 | 15.0 | 1 | 0 | 0 | 3 | 29.0 | 7.5 | 30 | 0.67 | 119 | 256 | never |
| `jitter_20` | 5 ms | copies d1+d2, 2x | 0 | 3 | 15.0 | 1 | 0 | 0 | 3 | 29.0 | 7.5 | 30 | 0.67 | 119 | 256 | never |
| `jitter_20` | 5 ms | switch to 10 ms + FEC | 0 | 3 | 15.0 | 1 | 0 | 0 | 3 | 29.0 | 7.5 | 30 | 0.67 | 119 | 256 | never |
| `jitter_20` | 10 ms | today (FEC + copies on runs) | 0 | 3 | 30.0 | 3 | 0 | 0 | 3 | 28.9 | 12.5 | 30 | 0.75 | 118 | 187 | never |
| `jitter_20` | 20 ms | today (FEC + copies on runs) | 0 | 22 | 440.0 | 22 | 0 | 0 | 22 | 37.8 | 22.5 | 40 | 1.35 | 119 | 153 | never |
| `reorder_5` | 2.5 ms | today (nothing below 10 ms) | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 10.0 | 5.0 | 22 | 0.66 | 120 | 396 | never |
| `reorder_5` | 2.5 ms | copies d1, 1.5x | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 10.0 | 5.0 | 22 | 0.66 | 120 | 396 | never |
| `reorder_5` | 2.5 ms | copies d1+d2, 1.5x (ships) | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 10.0 | 5.0 | 22 | 0.66 | 120 | 396 | never |
| `reorder_5` | 2.5 ms | copies d1+d2, 2x | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 10.0 | 5.0 | 22 | 0.66 | 120 | 396 | never |
| `reorder_5` | 2.5 ms | switch to 10 ms + FEC | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 10.0 | 5.0 | 22 | 0.66 | 120 | 396 | never |
| `reorder_5` | 5 ms | today (nothing below 10 ms) | 0 | 1 | 5.0 | 1 | 0 | 0 | 1 | 20.0 | 7.5 | 25 | 0.66 | 119 | 256 | never |
| `reorder_5` | 5 ms | copies d1, 1.5x | 0 | 1 | 5.0 | 1 | 0 | 0 | 1 | 20.0 | 7.5 | 25 | 0.66 | 119 | 256 | never |
| `reorder_5` | 5 ms | copies d1+d2, 1.5x (ships) | 0 | 1 | 5.0 | 1 | 0 | 0 | 1 | 20.0 | 7.5 | 25 | 0.66 | 119 | 256 | never |
| `reorder_5` | 5 ms | copies d1+d2, 2x | 0 | 1 | 5.0 | 1 | 0 | 0 | 1 | 20.0 | 7.5 | 25 | 0.66 | 119 | 256 | never |
| `reorder_5` | 5 ms | switch to 10 ms + FEC | 0 | 1 | 5.0 | 1 | 0 | 0 | 1 | 20.0 | 7.5 | 25 | 0.66 | 119 | 256 | never |
| `reorder_5` | 10 ms | today (FEC + copies on runs) | 0 | 1 | 10.0 | 1 | 0 | 0 | 1 | 19.9 | 12.5 | 25 | 0.72 | 118 | 187 | never |
| `reorder_5` | 20 ms | today (FEC + copies on runs) | 0 | 8 | 160.0 | 8 | 0 | 0 | 8 | 36.3 | 22.5 | 35 | 0.74 | 119 | 153 | never |
| `loss_1` | 2.5 ms | today (nothing below 10 ms) | 43 | 43 | 107.5 | 43 | 0 | 0 | 0 | 10.0 | 5.0 | 22 | 0.75 | 120 | 396 | never |
| `loss_1` | 2.5 ms | copies d1, 1.5x | 43 | 43 | 107.5 | 43 | 0 | 0 | 0 | 10.0 | 5.0 | 22 | 0.75 | 120 | 396 | never |
| `loss_1` | 2.5 ms | copies d1+d2, 1.5x (ships) | 43 | 43 | 107.5 | 43 | 0 | 0 | 0 | 10.0 | 5.0 | 22 | 0.75 | 120 | 396 | never |
| `loss_1` | 2.5 ms | copies d1+d2, 2x | 43 | 43 | 107.5 | 43 | 0 | 0 | 0 | 10.0 | 5.0 | 22 | 0.75 | 120 | 396 | never |
| `loss_1` | 2.5 ms | switch to 10 ms + FEC | 43 | 43 | 107.5 | 43 | 0 | 0 | 0 | 10.0 | 5.0 | 22 | 0.75 | 120 | 396 | never |
| `loss_1` | 5 ms | today (nothing below 10 ms) | 24 | 24 | 120.0 | 24 | 0 | 0 | 0 | 10.0 | 7.5 | 25 | 0.73 | 119 | 256 | never |
| `loss_1` | 5 ms | copies d1, 1.5x | 24 | 24 | 120.0 | 24 | 0 | 0 | 0 | 10.0 | 7.5 | 25 | 0.73 | 119 | 256 | never |
| `loss_1` | 5 ms | copies d1+d2, 1.5x (ships) | 24 | 24 | 120.0 | 24 | 0 | 0 | 0 | 10.0 | 7.5 | 25 | 0.73 | 119 | 256 | never |
| `loss_1` | 5 ms | copies d1+d2, 2x | 24 | 24 | 120.0 | 24 | 0 | 0 | 0 | 10.0 | 7.5 | 25 | 0.73 | 119 | 256 | never |
| `loss_1` | 5 ms | switch to 10 ms + FEC | 24 | 24 | 120.0 | 24 | 0 | 0 | 0 | 10.0 | 7.5 | 25 | 0.73 | 119 | 256 | never |
| `loss_1` | 10 ms | today (FEC + copies on runs) | 13 | 13 | 130.0 | 13 | 0 | 0 | 0 | 10.0 | 12.5 | 25 | 0.79 | 118 | 187 | never |
| `loss_1` | 20 ms | today (FEC + copies on runs) | 6 | 6 | 120.0 | 6 | 0 | 0 | 0 | 20.0 | 22.5 | 35 | 0.93 | 119 | 153 | never |
| `loss_3` | 2.5 ms | today (nothing below 10 ms) | 147 | 147 | 367.5 | 141 | 0 | 0 | 0 | 10.0 | 5.0 | 22 | 1.59 | 120 | 396 | never |
| `loss_3` | 2.5 ms | copies d1, 1.5x | 147 | 9 | 22.5 | 9 | 0 | 138 | 0 | 10.0 | 5.0 | 22 | 0.81 | 181 | 456 | 0.29 s |
| `loss_3` | 2.5 ms | copies d1+d2, 1.5x (ships) | 147 | 3 | 7.5 | 3 | 0 | 144 | 0 | 10.0 | 5.0 | 22 | 1.02 | 186 | 461 | 0.29 s |
| `loss_3` | 2.5 ms | copies d1+d2, 2x | 147 | 3 | 7.5 | 3 | 0 | 144 | 0 | 10.0 | 5.0 | 22 | 0.86 | 240 | 515 | 0.29 s |
| `loss_3` | 2.5 ms | switch to 10 ms + FEC | 147 | 22 | 175.0 | 20 | 15 | 0 | 3 | 18.9 | 15.2 | 22 | 1.44 | 103 | 178 | 0.29 s |
| `loss_3` | 5 ms | today (nothing below 10 ms) | 65 | 65 | 325.0 | 62 | 0 | 0 | 0 | 10.0 | 7.5 | 25 | 0.93 | 119 | 256 | never |
| `loss_3` | 5 ms | copies d1, 1.5x | 65 | 8 | 40.0 | 8 | 0 | 57 | 0 | 18.8 | 7.5 | 25 | 0.76 | 175 | 312 | 0.58 s |
| `loss_3` | 5 ms | copies d1+d2, 1.5x (ships) | 65 | 5 | 25.0 | 5 | 0 | 60 | 0 | 18.8 | 7.5 | 25 | 0.89 | 178 | 315 | 0.58 s |
| `loss_3` | 5 ms | copies d1+d2, 2x | 65 | 5 | 25.0 | 5 | 0 | 60 | 0 | 18.8 | 7.5 | 25 | 0.80 | 232 | 369 | 0.58 s |
| `loss_3` | 5 ms | switch to 10 ms + FEC | 65 | 21 | 180.0 | 19 | 22 | 0 | 3 | 18.9 | 15.5 | 25 | 1.37 | 104 | 177 | 0.58 s |
| `loss_3` | 10 ms | today (FEC + copies on runs) | 21 | 21 | 210.0 | 21 | 0 | 0 | 0 | 10.0 | 16.0 | 25 | 1.37 | 106 | 174 | 1.15 s |
| `loss_3` | 20 ms | today (FEC + copies on runs) | 12 | 12 | 240.0 | 12 | 0 | 0 | 0 | 20.0 | 25.6 | 35 | 1.30 | 95 | 129 | 2.28 s |
| `loss_5` | 2.5 ms | today (nothing below 10 ms) | 228 | 226 | 565.0 | 212 | 0 | 0 | 0 | 10.0 | 5.0 | 27 | 1.18 | 120 | 396 | never |
| `loss_5` | 2.5 ms | copies d1, 1.5x | 228 | 20 | 50.0 | 18 | 0 | 206 | 0 | 10.0 | 5.0 | 27 | 0.85 | 181 | 457 | 0.27 s |
| `loss_5` | 2.5 ms | copies d1+d2, 1.5x (ships) | 228 | 8 | 20.0 | 7 | 0 | 218 | 0 | 10.0 | 5.0 | 27 | 1.03 | 186 | 461 | 0.27 s |
| `loss_5` | 2.5 ms | copies d1+d2, 2x | 228 | 8 | 20.0 | 7 | 0 | 218 | 0 | 10.0 | 5.0 | 27 | 0.87 | 241 | 516 | 0.27 s |
| `loss_5` | 2.5 ms | switch to 10 ms + FEC | 228 | 34 | 287.5 | 33 | 22 | 0 | 0 | 18.9 | 15.4 | 27 | 1.41 | 103 | 178 | 0.27 s |
| `loss_5` | 5 ms | today (nothing below 10 ms) | 115 | 113 | 565.0 | 106 | 0 | 0 | 0 | 10.0 | 7.5 | 35 | 1.09 | 119 | 256 | never |
| `loss_5` | 5 ms | copies d1, 1.5x | 115 | 13 | 65.0 | 12 | 0 | 100 | 0 | 10.0 | 7.5 | 35 | 0.81 | 175 | 313 | 0.52 s |
| `loss_5` | 5 ms | copies d1+d2, 1.5x (ships) | 115 | 9 | 45.0 | 8 | 0 | 104 | 0 | 18.6 | 7.5 | 35 | 0.94 | 178 | 316 | 0.52 s |
| `loss_5` | 5 ms | copies d1+d2, 2x | 115 | 9 | 45.0 | 8 | 0 | 104 | 0 | 18.6 | 7.5 | 35 | 0.84 | 232 | 370 | 0.52 s |
| `loss_5` | 5 ms | switch to 10 ms + FEC | 115 | 32 | 285.0 | 31 | 28 | 0 | 0 | 18.9 | 15.6 | 35 | 1.42 | 104 | 176 | 0.52 s |
| `loss_5` | 10 ms | today (FEC + copies on runs) | 56 | 54 | 540.0 | 54 | 0 | 0 | 0 | 10.0 | 12.6 | 45 | 1.65 | 168 | 237 | 1.17 s |
| `loss_5` | 20 ms | today (FEC + copies on runs) | 30 | 28 | 560.0 | 28 | 0 | 0 | 0 | 20.0 | 22.6 | 75 | 1.33 | 166 | 200 | 2.32 s |
| `burst_3x3` | 2.5 ms | today (nothing below 10 ms) | 120 | 120 | 300.0 | 40 | 0 | 0 | 0 | 10.0 | 5.0 | 22 | 0.76 | 120 | 396 | never |
| `burst_3x3` | 2.5 ms | copies d1, 1.5x | 120 | 81 | 202.5 | 40 | 0 | 39 | 0 | 10.0 | 5.0 | 22 | 0.90 | 181 | 457 | 0.26 s |
| `burst_3x3` | 2.5 ms | copies d1+d2, 1.5x (ships) | 120 | 42 | 105.0 | 40 | 0 | 78 | 0 | 10.0 | 5.0 | 22 | 1.09 | 186 | 461 | 0.26 s |
| `burst_3x3` | 2.5 ms | copies d1+d2, 2x | 120 | 42 | 105.0 | 40 | 0 | 78 | 0 | 10.0 | 5.0 | 22 | 0.94 | 241 | 516 | 0.26 s |
| `burst_3x3` | 2.5 ms | switch to 10 ms + FEC | 120 | 19 | 145.0 | 15 | 15 | 0 | 3 | 18.9 | 15.4 | 22 | 1.40 | 103 | 177 | 0.26 s |
| `burst_3x3` | 5 ms | today (nothing below 10 ms) | 66 | 66 | 330.0 | 22 | 0 | 0 | 0 | 10.0 | 7.5 | 25 | 0.80 | 119 | 256 | never |
| `burst_3x3` | 5 ms | copies d1, 1.5x | 66 | 47 | 235.0 | 22 | 0 | 19 | 0 | 19.0 | 7.5 | 25 | 0.85 | 175 | 313 | 0.51 s |
| `burst_3x3` | 5 ms | copies d1+d2, 1.5x (ships) | 66 | 28 | 140.0 | 22 | 0 | 38 | 0 | 19.0 | 7.5 | 25 | 0.93 | 178 | 316 | 0.51 s |
| `burst_3x3` | 5 ms | copies d1+d2, 2x | 66 | 28 | 140.0 | 22 | 0 | 38 | 0 | 19.0 | 7.5 | 25 | 0.82 | 232 | 370 | 0.51 s |
| `burst_3x3` | 5 ms | switch to 10 ms + FEC | 66 | 24 | 210.0 | 20 | 11 | 0 | 3 | 18.9 | 15.6 | 25 | 1.34 | 103 | 176 | 0.51 s |
| `burst_3x3` | 10 ms | today (FEC + copies on runs) | 30 | 30 | 300.0 | 30 | 0 | 0 | 0 | 10.0 | 12.9 | 25 | 1.04 | 161 | 230 | 1.96 s |
| `burst_3x3` | 20 ms | today (FEC + copies on runs) | 18 | 18 | 360.0 | 18 | 0 | 0 | 0 | 20.0 | 23.3 | 35 | 1.02 | 147 | 181 | 3.90 s |

### One-sided loss: 3 % towards the listener, a clean way back

| network | packet | sender | lost packets | concealed frames | concealed ms | dropouts | rebuilt by FEC | played from copies | late | mean buffer ms | packet + codec ms | first sound ms | LSD dB | payload kbit/s | wire kbit/s (min) | recovery on at |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `loss_3 one-sided` | 2.5 ms | own incoming loss only | 147 | 147 | 367.5 | 141 | 0 | 0 | 0 | 10.0 | 5.0 | 22 | 1.59 | 120 | 396 | never |
| `loss_3 one-sided` | 2.5 ms | plus the listener's report | 147 | 4 | 10.0 | 4 | 0 | 143 | 0 | 10.0 | 5.0 | 22 | 1.01 | 184 | 459 | 0.50 s |
| `loss_3 one-sided` | 5 ms | own incoming loss only | 65 | 65 | 325.0 | 62 | 0 | 0 | 0 | 10.0 | 7.5 | 25 | 0.93 | 119 | 256 | never |
| `loss_3 one-sided` | 5 ms | plus the listener's report | 65 | 6 | 30.0 | 6 | 0 | 59 | 0 | 18.7 | 7.5 | 25 | 0.89 | 175 | 312 | 1.00 s |
| `loss_3 one-sided` | 10 ms | own incoming loss only | 21 | 21 | 210.0 | 21 | 0 | 0 | 0 | 10.0 | 12.5 | 25 | 1.00 | 118 | 187 | never |
| `loss_3 one-sided` | 10 ms | plus the listener's report | 21 | 21 | 210.0 | 21 | 0 | 0 | 0 | 10.0 | 15.9 | 25 | 1.35 | 106 | 175 | 1.50 s |

Without the report a sender on a lossy upload never switches anything on. With it, copies start within 0.5–1 s (2.5 and 5 ms) and conceal 10 and 30 ms instead of 367.5 and 325 ms. With 10 ms packets the report switches FEC on, which at a 10 ms buffer does not rebuild anything (see above).

## Not done

- No physical listening test and no call between two PCs on different networks. Compare by ear, especially 5 ms packets while the buffer rises.
- Listeners who never talk cannot report; a one-sided upload problem towards a silent listener is still not seen.
- Fresh profiles that never saved voice settings use `AudioSettings::default()` (10 ms packets, 96 kbit/s), not `new_profile()`: `fluxer_bridge::media::audio_settings()` falls back to `Default`. Only "Reset voice and video settings" applies `new_profile()`. Not changed here.
- Opus FEC on 10 ms packets is ineffective while the buffer stays at 10 ms. Letting a late FEC packet raise the buffer, as late copies now do for short packets, would be the next thing to measure.

## Reproduce

Build environment as in `docs/building.md` (vcvars, `LK_CUSTOM_WEBRTC`). Then:

```bash
cargo test -j 8 -p relay-client --bin relay -- --ignored --nocapture --exact voice_jitter::tests::report_short_packet_recovery_tables
```

The regression tests are `short_packets_recover_measured_loss_with_copies_without_more_delay` and `a_listener_report_turns_recovery_on_for_loss_on_our_upload_only` in `voice_jitter.rs`, and `short_packet_copies_go_out_unless_someone_shows_an_older_relay` and `loss_reports_ride_on_notes_and_reach_only_the_person_they_name` in `voice_jitter/redundancy.rs`.
