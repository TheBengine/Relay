# Measured the same way for both windows

`compare/rig/up.sh <web folder>` then `node compare/measure.js --base http://127.0.0.1:53101`.
Headless Chromium in a 4-core cloud container, software drawing, server and
window program on the same machine. Good for comparing the two, not for what a PC with
WebView2 shows: nothing here was measured on Windows. Medians of 5 rounds; two
runs of each window, taken in turns on 23 December, with nothing else running.
The Rust window is the release build (`scripts/window.sh --release`).

| | Present window (2.1.0) | Rust window |
| --- | --- | --- |
| To a channel with a long history: shown | 143, 146 ms | 99, 122 ms |
| the same, processor time | 159, 152 | 114, 129 |
| To a channel with a short one: shown | 101, 92 | 70, 74 |
| the same, processor time | 123, 107 | 82, 88 |
| To the friends page: shown | 31, 33 | 27, 31 |
| the same, processor time | 67, 67 | 50, 57 |
| Back to the community: shown | 113, 121 | 73, 87 |
| the same, processor time | 159, 158 | 115, 162 |
| Typing, processor time per key | 4.8, 4.0 | 2.5, 3.4 |
| Start, nothing cached: something seen | 232, 213 | **240, 276** |
| Start, nothing cached: usable | 923, 890 | 732, 754 |
| Start, second time: something seen | 178, 177 | 173, **225** |
| Start, second time: usable | 903, 860 | 669, 736 |
| Start, third time: something seen | 159, 167 | **232, 197** |
| Start, third time: usable | 755, 714 | 618, 672 |
| Processor time of the third start | 979, 930 | 513, 639 |
| Memory of the page's process | 196, 193 MB | 157, 156 MB |
| of it script objects + buffers | 57 + 14 MB | 6 + 0.3 MB (the program's own memory is not in it) |
| Elements in the page | 3634 | **5082** |
| Read during a start: program | 13.1 MB | **21.3 MB** |
| the same, styles and fonts | 2.1 MB | 2.3 MB |

Bold is where the Rust window is worse. Runs of the same window differ by up to
40 %, so a difference of a few milliseconds says nothing.

- **The program is larger**: one file of 21.0 MB (7.4 MB packed, but
  relay-web sends it as it is). The present window reads 13.1 MB in many files at a start and more
  later, out of 50.9 MB of scripts. The first release build was 35.1 MB; `opt-level = "s"`
  with full link-time optimisation made it 21.0 MB and no slower (measured
  one after the other). About 4 MB of the 35 were the readers of the
  server's JSON, each made twice.
- **Something seen** is the kept picture of the last screen, in both windows
  (`page/window_picture.js`, `crates/app/src/window_picture`). Without it the Rust window
  showed its first message after 490-540 ms and was usable then. With
  it, it is usable 100-200 ms later than that, because it starts after the picture
  shows and waits up to 150 ms for the avatars before it takes the picture
  away. Still sooner than the present window.
- More elements: not looked into.
- In the rig relay-server answers the messages of a channel with a picture in 107 ms,
  every time, and one without in 2-3 ms. Both windows wait for that; it is
  in Relay itself, not in a window.

Until 23 December the script waited for a start with Playwright's own waiting, which looks only
about every half second. It now looks in the page at every frame, so older
numbers of a start (such as "usable after 1034 ms") are too high and are left out here.

`node compare/start-picture.js --base …` tries the kept picture: that it shows, that it equals the
window that replaces it (0 pixels off), and that what is written, sent and clicked meanwhile is not lost.
