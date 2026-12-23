# Measured the same way for both windows

`compare/rig/up.sh <web folder>` then `node compare/measure.js --base http://127.0.0.1:53101`.
Headless Chromium in a 4-core cloud container, software drawing, server and
window program on the same machine. Good for comparing the two, not for what a PC with
WebView2 shows. Medians of 5 rounds.

| | Present window (2.1.0), two runs | Rust window |
| --- | --- | --- |
| To a channel with a long history: shown / processor time | 161, 161 ms / 165, 166 ms | |
| To a channel with a short one | 129, 102 / 147, 135 | |
| To the friends page | 38, 38 / 71, 73 | |
| Back to the community | 154, 133 / 216, 177 | |
| Typing, processor time per key | 5.8, 5.6 | |
| Start, nothing cached: something seen | 338, 313 | |
| Start, nothing cached: usable | 1034, 948 | |
| Start, cached: something seen | 360, 324 | |
| Start, cached: usable | 1018, 963 | |
| Processor time of a cached start | 1152, 1024 | |
| Memory: script objects + buffers | 56 + 14 MB | |

"Something seen" at a start is the kept picture of the last screen
(`fluxer-boot-frame`). The early trials did not count it: they compared their
180-360 ms with the present window's *usable* time. The Rust window should be
usable about as soon as the present one shows its picture; if it is not, it
needs such a picture too.
