# Measured the same way for both windows

`compare/rig/up.sh <web folder>` then `node compare/measure.js --base http://127.0.0.1:53101`.
Headless Chromium in a 4-core cloud container, software drawing, server and
window program on the same machine. Good for comparing the two, not for what a PC with
WebView2 shows: nothing here was measured on Windows. Medians of 5 rounds; two
runs of each window on 23 December, with nothing else running.
The Rust window is the release build (`scripts/window.sh --release`) of all parts joined.

| | Present window (2.1.0) | Rust window |
| --- | --- | --- |
| To a channel with a long history: shown | 146, 131 ms | 111, 121 ms |
| the same, processor time | 152, 137 | 127, 127 |
| To a channel with a short one: shown | 92, 85 | 76, 87 |
| the same, processor time | 107, 104 | 89, 97 |
| To the friends page: shown | 33, 32 | 31, 30 |
| the same, processor time | 67, 71 | 60, 52 |
| Back to the community: shown | 121, 115 | 81, 90 |
| the same, processor time | 158, 156 | 131, 134 |
| Typing, processor time per key | 4.0, 4.1 | 3.0, 2.9 |
| Start, nothing cached: something seen | 213, 245 | **242, 263** |
| Start, nothing cached: usable | 890, 949 | 501, 546 |
| Start, second time: something seen | 177, 189 | **228, 237** |
| Start, second time: usable | 860, 920 | 501, 519 |
| Start, third time: something seen | 167, 174 | **209, 205** |
| Start, third time: usable | 714, 773 | 470, 474 |
| Processor time of the third start | 930, 987 | 532, 541 |
| Memory of the page's process | 193, 199 MB | 165, 167 MB |
| of it script objects + buffers | 56 + 14 MB | 6 + 0.7 MB (the program's own memory is not in it) |
| Elements in the page | 3634 | **5179** |
| Read during a start: program | 13.1 MB | **24.0 MB** |
| the same, styles and fonts | 2.1 MB | 2.3 MB |

Bold is where the Rust window is worse. Runs of the same window differ by up to
15-40 %, so a difference of a few milliseconds says nothing: channel changes are
quicker, but far from the 38-52 ms of the early trials.

- **The program is larger**: one file of 23.7 MB, and relay-web sends it as it is,
  not packed. The present window reads 13.1 MB in many files at a start, out of 50.9 MB of
  scripts. `opt-level = "s"` with full link-time optimisation made the same source 35.1 -> 20.9 MB
  and no slower (measured one after the other). About 4 MB of the 35 were
  the readers of the server's JSON, each made twice (from text and from a `Value`).
- **Something seen** is the kept picture of the last screen in both windows
  (`crates/area-frame/src/boot_state`). The Rust window starts only after it shows (`scripts/page.py`),
  so that the program does not hold it up.
- More elements: not looked into.
- In the rig relay-server answers the messages of a channel with a picture in 107 ms,
  every time, and one without in 2-3 ms. Both windows wait for that; it is
  in Relay itself, not in a window.

Until 23 December the script waited for a start with Playwright's own waiting, which looks only
about every half second. It now looks in the page at every frame, so older
numbers of a start (such as "usable after 1034 ms") are too high and are left out here.

`node compare/start-picture.js --base …` tries the kept picture: that it shows, that it equals the
window that replaces it (0 pixels off), and that what is written, sent and clicked meanwhile is not lost.
