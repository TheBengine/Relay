# Measured the same way for both windows

`compare/rig/up.sh <web folder>` then `node compare/measure.js --base http://127.0.0.1:53101`.
Headless Chromium in a 4-core cloud container, software drawing, server and
window program on the same machine. Good for comparing the two, not for what a PC with
WebView2 shows: nothing here was measured on Windows. Medians of 5 rounds; two
runs of each window on 23 December, with nothing else running.
The Rust window is the release build (`scripts/window.sh --release`) of all parts joined.

| | Present window (2.1.0) | Rust window |
| --- | --- | --- |
| To a channel with a long history: shown | 121, 140 ms | 104, 102 ms |
| the same, processor time | 125, 160 | 113, 109 |
| To a channel with a short one: shown | 82, 102 ms | 63, 66 ms |
| the same, processor time | 105, 115 | 80, 82 |
| To the friends page: shown | 31, 33 ms | 27, 31 ms |
| the same, processor time | 61, 64 | 48, 52 |
| Back to the community: shown | 100, 104 ms | 72, 74 ms |
| the same, processor time | 136, 153 | 115, 120 |
| Typing, processor time per key | 3.7, 4.5 | 2.9, 2.6 |
| Start, nothing cached: something seen | 187, 236 | **240, 263** |
| Start, nothing cached: usable | 821, 930 | 446, 472 |
| Start, second time: something seen | 161, 189 | **218, 227** |
| Start, second time: usable | 806, 920 | 424, 434 |
| Start, third time: something seen | 156, 161 | **197, 207** |
| Start, third time: usable | 634, 713 | 437, 490 |
| Opened anew: something seen | 184, 185 | 167, 180 |
| Opened anew: usable | 1197, 1204 | 612, 621 |
| Processor time of the third start | 805, 926 | 509, 515 |
| Memory of the page's process | 198, 199 MB | 164, 161 MB |
| of it script objects + buffers | 56 + 14 MB | 6 + 0.7 MB (the program's own memory is not in it) |
| Elements in the page | 3634 | 3496 |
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
- **Elements**: the number counts everything in memory, also what is no longer in the page. In the page
  the two windows have the same elements. The Rust window had 5179 because the search field's popover and the
  text field kept their elements in refs, which rest for a while after their component is gone
  (`REST` in `crates/view/src/handle.rs`), and one element keeps its whole page. They now let go when they
  leave. A component that keeps an element in a ref or a handle of its own has to clear it in its clean-up.
- **"Start" is a reload** of the page, "opened anew" a new page, as when Relay is started. After a reload the
  Rust window shows its first picture 40 to 65 ms later. About 20 ms of that is taking the old page down;
  the rest was not found. Opened anew it is not later, so nothing was changed for it.
- In the rig relay-server answers the messages of a channel with a picture in 107 ms,
  every time, and one without in 2-3 ms. Both windows wait for that; it is
  in Relay itself, not in a window.

Until 23 December the script waited for a start with Playwright's own waiting, which looks only
about every half second. It now looks in the page at every frame, so older
numbers of a start (such as "usable after 1034 ms") are too high and are left out here.

`node compare/start-picture.js --base …` tries the kept picture: that it shows, that it equals the
window that replaces it (0 pixels off), and that what is written, sent and clicked meanwhile is not lost.

## Calls

`node compare/measure-calls.js --port 53100` (the port of the rig's server). 23 December, release build, three runs of each window in turn, medians of 11 joins
in each run. Two people are really in the call; two more and who speaks are told to the page, the same way in both windows. No sound card and no pictures.

| | Present window (2.1.0) | Rust window |
| --- | --- | --- |
| Click on a voice channel until the call view stands | 436, 385, 444 ms | 281, 308, 287 ms |
| the same until the panel says "In voice chat" | 483, 425, 492 ms | 293, 327, 307 ms |
| Processor time for one join | 444, 377, 456 ms | 205, 219, 215 ms |
| Four people, nobody speaks: processor time per second | 69.5, 68.7, 70.1 ms | 11.5, 11.3, 10.4 ms |
| Four people, rings change four times a second | 198.4, 186.1, 183.5 ms | 64, 65.5, 64.7 ms |
| Memory after one join and leave: script + buffers + WebAssembly | 72, 72, 72 MB | 19, 19, 19 MB |
| the same after ten more | 77, 77, 77 MB | 19, 19, 19 MB |
| of the page itself (embedder), after one and after ten more | 9.5 → 9.5, 9 → 9.3, 9.2 → 9.4 MB | 8.9 → 9.6, 8.8 → 9.9, 8.9 → 9.7 MB |
| Elements, after one and after ten more | 4391 → 2458, 4391 → 2458, 4391 → 2458 | 3995 → 5517, 3995 → 5517, 3995 → 5517 |

- The Rust window does not grow with calls: a separate test gave the Rust window the same number of elements after 4 and after 12 joins (5422). It keeps more old elements than the
  present window (a message field and some search fields), but always the same number.
- Trap: Playwright's `waitForSelector` keeps the element it found, and with it the whole page of that moment. With it both windows seemed to leak 1400 elements for each join.

## Where the time of a channel change goes

`node compare/switch.js --base …` (with `RIG_DIR` of the rig): 16 changes between two channels of 40 messages that are
already loaded, no wait for Relay in it. "Shown" is from the click to the second frame that has the new channel, as in
`scripts/try-window.py`. 23 December, Linux, release build, in turn with the present window; runs differ by about 15 %.

| | Shown | Script in the click | Style | Layout | Painting |
| --- | --- | --- | --- | --- | --- |
| Present window | 112-145 ms | 89-113 | 16-21 | 7-9 | 6 |
| Rust window before | 109, 110 | 71-74 | 21 | 8 | 6 |
| elements made in one call, old rows freed later, own memory for small pieces | 86-101 | 53-59 | 18-20 | 8 | 6 |
| rows of the channel list that stay the same are not drawn again | 82-92 | 47-55 | 16-20 | 8 | 6 |

- **Elements** (`crates/view/src/make.rs`): a change wrote 4000-6200 attributes, each with its own call and its texts
  decoded anew, and removed 900-1300 that were never there. Now each element is one call; texts are kept in the browser
  under numbers, and elements that share their fixed attributes are copies of one model.
- **Taken down**: what leaves the page ends its effects at once, but its memory is freed when the browser is idle.
- **Channel list**: every row was drawn once or twice, because "something was read somewhere" reached all of them.
  They now draw again only when their own answer changes (`use_computed` in `channel_item.rs`).
- Dates, the 12-hour question and the sorted list of languages for a text file are kept.
- **Left**: style and layout (about 28 ms) are the same in both windows, as the elements are. The page has 9800 style
  rules, of which 2300 belong to something on screen; with only those the style part fell from 24 to 16-18 ms in a trial.
  Not done: a second style file helps only while it is out of the page. Added after the first picture it costs the same
  as today, and added when a window first opens the gain ends there; taking it out again draws the whole page anew.

## Size and start

`python3 scripts/bytes.py target/wasm32-unknown-unknown/release/app.wasm` says what the bytes are: per crate, and per function that is made
for many types. 23 December, all parts joined, file as relay-web sends it:

| Step | Program |
| --- | --- |
| `opt-level = 3`, thin link-time optimisation | 39.9 MB |
| `opt-level = "s"`, full, one unit | 23.8 MB |
| structs are read from objects only (`libraries/serde_json`), hooks and handlers without copies | 20.0 MB |
| the same with what was joined until 22:00 UTC | 20.8 MB, against 24.6 MB of the same day's source without the last step |

Measured in turn, before (24.6 MB), after, before, after; medians of 5 rounds. The container was about half as quick as for
the first table, so compare only within this one:

| | Before | After |
| --- | --- | --- |
| To a channel with a long history: shown | 185, 203 ms | 220, 205 ms |
| the same, processor time | 192, 210 | 240, 208 |
| To a channel with a short one: shown | 137, 153 | 148, 135 |
| To the friends page: shown | 56, 55 | 50, 54 |
| Back to the community: shown | 141, 172 | 159, 146 |
| Typing, processor time per key | 9.3, 9.7 | 8.6, 8.4 |
| Start, nothing cached: something seen | 558, 474 | 460, 468 |
| Start, nothing cached: usable | 1016, 1075 | 963, 981 |
| Start, second time: usable | 871, 985 | 852, 956 |
| Start, third time: usable | 950, 862 | 932, 911 |
| Opened anew: usable | 1241, 1314 | 1182, 1279 |
| Memory of the page's process | 169, 168 MB | 158, 156 MB |

So 16 % smaller and 11 MB less memory. The first start is some 70 ms quicker, which is hardly more than the runs differ;
channel changes are the same within that.

- **What made it large**: `serde_json` made the reader of every struct twice, from an object and from an array, which no
  server of ours sends. And code around a closure is made again for each closure: `use_effect` 742 times. Keep such
  functions thin: what does not depend on the type goes into a function of its own, `#[inline(never)]` (`crates/view/src/hooks.rs`).
- **The page** starts to read and compile the program in its first line and asks for the small files at once (`scripts/page.py`).
- **The emojis' table** is read with a quicker hash; it took 16 ms of the start in a profile.
- **Tried and left out: two files.** A start uses 8,400 of 44,000 functions. Binaryen's `wasm-split` with that list gave a first file of
  10 MB and three parts read afterwards, and it worked. But on Linux it was read no sooner, and joining 29,000 stand-ins cost
  30 to 45 ms at every start. If the first start on Windows is still held up by reading, this is the next thing to try there.
- **`wasm-opt -Oz`** gave 19.5 instead of 20.0 MB and showed no clear difference in speed; `-O3` stays.
- **Left**: about 1 MB is `slice::sort` made for 200 types. The standard library has a small one (`optimize_for_size`), but then it has to be built with
  the program, which needs `RUSTC_BOOTSTRAP` and `rust-src` everywhere.
- **Not measured on Windows** by this part.
