# Measured the same way for both windows

`compare/rig/up.sh <web folder>` then `node compare/measure.js --base http://127.0.0.1:53101`.
Headless Chromium in a 4-core cloud container, software drawing, server and
window program on the same machine. Good for comparing the two, not for what a PC with
WebView2 shows; for that see "In the real Relay on Windows" below. Middle of five runs of each window in turn, 3 rounds
each, 23 and 24 December, with the lowest and highest run in brackets.
The Rust window is the release build (`scripts/window.sh --release`).

The newest of both, 24 December: main at 72c25c2c (Relay 2.1.3) with its own window, and the Rust window of 58ef0e87. 2 rounds a run.

| | Present window | Rust window |
| --- | --- | --- |
| To a channel not loaded yet: shown, ms | 193 (179-204) | 107 (96-128) |
| To a channel with a long history: shown | 209 (185-266) | 137 (125-147) |
| the same, processor time | 217 (197-278) | 143 (131-159) |
| To a channel with a short one: shown | 97 (95-115) | 63 (53-71) |
| the same, processor time | 125 (120-142) | 80 (68-89) |
| To the friends page: shown | 34 (30-42) | 23 (22-30) |
| Back to the community: shown | 108 (100-153) | 63 (58-89) |
| Typing, processor time per key | 4.3 (3.6-4.5) | 2.9 (2.5-3.7) |
| Start, nothing cached: something seen | 262 (219-279) | 258 (206-269) |
| Start, nothing cached: usable | 1229 (1138-1335) | 514 (425-555) |
| Start, second time: something seen | 168 (161-194) | **218 (189-254)** |
| Start, second time: usable | 774 (730-855) | 486 (424-565) |
| Start, third time: something seen | 154 (142-219) | **190 (159-266)** |
| Start, third time: usable | 739 (581-808) | 417 (378-547) |
| Opened anew: something seen | 183 (164-195) | 181 (158-192) |
| Opened anew: usable | 1141 (1033-1227) | 596 (538-659) |
| Memory of the page's process, MB | 189 (186-191) | 154 (154-155) |
| Elements | 3634 | **4259** |
| Read during a start: program | 13.1 MB | **21.2 MB** |

Bold is where the Rust window is worse. Its elements were 3496 before the changes to channel switching, which free the rows of a
channel that was left only when the browser is idle.

### Before and after Relay passed answers on at once

3 rounds a run, the Rust window of 21:50 UTC on 23 December, before the changes under "Where the time of a channel change goes"
and "Size and start". "Before" is Relay as in 2.1.0, "after" is main with PR 102 (answers of the server are passed on at once, not at the next look
every 100 ms) and the repair of the busy loop that PR 102 uncovered (see below).

| | Present, before | Rust, before | Present, after | Rust, after |
| --- | --- | --- | --- | --- |
| To a channel not loaded yet: shown, ms | 244 (158-333) | 228 (221-250) | 176 (146-243) | 142 (125-150) |
| To a channel with a long history: shown | 178 (146-212) | 123 (111-148) | 164 (151-186) | 112 (110-125) |
| the same, processor time | 189 (153-312) | 140 (120-170) | 172 (157-249) | 132 (123-136) |
| To a channel with a short one: shown | 110 (95-132) | 81 (71-104) | 112 (102-119) | 73 (65-87) |
| To the friends page: shown | 42 (36-49) | 34 (29-41) | 39 (33-46) | 26 (26-31) |
| Back to the community: shown | 128 (116-154) | 93 (73-109) | 130 (114-133) | 78 (70-94) |
| Typing, processor time per key | 5.6 (4.2-8.1) | 4.0 (3.2-5.0) | 5.0 (3.8-5.2) | 3.3 (2.7-4.3) |
| Start, nothing cached: usable | 956 (837-1128) | 591 (522-705) | 779 (675-1089) | 545 (469-616) |
| Start, third time: usable | 791 (611-1029) | 548 (478-634) | 578 (516-902) | 508 (435-598) |
| Opened anew: usable | 1306 (1084-1467) | 752 (735-837) | 1139 (994-1408) | 672 (636-818) |
| Opened anew: something seen | 219 (193-1229) | 214 (204-248) | 993 (217-1139) | 194 (176-223) |
| Memory of the page's process, MB | 194 (192-196) | 163 (161-165) | 194 (192-194) | 163 (161-163) |

The present, before, has ten runs and the Rust window, before, nine. Other numbers, from the evening of 23 December: script
objects and buffers 56 + 14 MB against 6 + 0.7 MB (the program's own memory is not in it); elements 3634 against 3496; read
during a start 13.1 MB of program against 24.0.

In "something seen" the present window either shows its kept picture after about 0.2 s or only the finished window after
about 1 s, in both columns; the middle falls on one side by chance. The script now changes channel shortly before each
start, and then that window seems not to have a picture of the new one yet. The Rust window had one every time.

Runs of the same window differ by up to 15-40 %, so a difference of a few milliseconds says nothing.
The early trials with a small page had 38-52 ms for a channel change.

- **The program is larger**: one file of 20.9 MB, and relay-web sends it as it is,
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
- **Relay's own 0.1 s**: the answer to a channel's messages took 107-112 ms, because Relay passed it on only when it looked, every
  100 ms. With PR 102 it takes 24 ms here.
- **The busy loop**: with PR 102 alone Relay kept a processor core at 100 % for the first 30 s after a start. The update check asks on every
  pass to be woken at its next time, a little sooner each time, and each such request woke the loop at once
  (`fluxer_bridge/mod.rs`, PR 110). With the repair it is 0.7 %.

Until 23 December the script waited for a start with Playwright's own waiting, which looks only
about every half second. It now looks in the page at every frame, so older
numbers of a start (such as "usable after 1034 ms") are too high and are left out here.

`node compare/start-picture.js --base …` tries the kept picture: that it shows, that it equals the
window that replaces it (0 pixels off), and that what is written, sent and clicked meanwhile is not lost.

## In the real Relay on Windows

Five of GitHub's standard Windows machines, each
with every combination in another order, `scripts/measure-window.py` (works on Linux too). relay.exe with its WebView2, seven channels of 40
messages, no graphics card. Middle of the five machines, lowest and highest in brackets, milliseconds.

The newest of both, 24 December, run 51484430373: main at 72c25c2c (Relay 2.1.3), the Rust window of 58ef0e87. The last two columns are the
same Rust window before and after "Size and start" (e6c0102c, 41372195), in main's Relay on the same machines.

| | Present, 2.1.1 | Present, main | Rust, main | Rust, 25 MB | Rust, 21 MB |
| --- | --- | --- | --- | --- | --- |
| Relay started until usable | 2333 (1979-2529) | 2314 (1989-2440) | 1550 (1254-1844) | 1632 (1376-1908) | 1577 (1387-1703) |
| Channel, first time | 266 (250-304) | 161 (156-173) | 116 (90-155) | 127 (99-139) | 113 (92-153) |
| Channel, again | 123 (117-161) | 119 (108-131) | 101 (75-133) | 102 (84-115) | 98 (84-122) |
| the same, processor time | 137 (127-173) | 127 (124-139) | 112 (91-152) | 113 (101-129) | 109 (102-143) |
| Typing, processor time per key | 6.5 (4.9-8.0) | 5.6 (4.9-6.6) | 3.7 (3.3-5.3) | 3.8 (3.0-5.1) | 4.3 (3.1-5.6) |
| Memory of the page's process, MB | 409 (402-437) | 413 (405-425) | 184 (175-188) | 191 (184-202) | 177 (173-192) |
| The very first start, first words or pictures, by the page's own clock (misleading, see below) | 976 (920-1032) | 960 (900-1008) | **1440 (808-1652)** | 1392 (1000-1740) | 1704 (852-1796) |
| of it until the program file had arrived | - | - | 1091 (506-1239) | 983 (500-1362) | 1267 (486-1400) |

- **The very first start**: the two rows above are by the page's own clock and compare different things; see "The very first start".
- **Relay itself**: the present window opens a channel for the first time about 105 ms sooner with main than with 2.1.1 (PR 102).

The run before, 51452577281, had main with PR 102 but with the busy loop (above): start and channels opened before were slower there in both
windows (present 2162 to 2377 and 114 to 131, Rust 1585 to 1847 and 107 to 142). With PR 110 that is over.

### The very first start

Nothing kept yet, six such starts per machine, five machines, main's Relay, run 51498541880 (24 December), milliseconds **from the moment
relay.exe is started**. The page's own clock, used before, begins again when a page loads itself anew. The present window does that on a
first start (its page names itself as the one it came from), so its 960 ms left out the wait for Relay's first answer and the whole first load.

| | Present | Rust | Rust, grey card before the style sheet |
| --- | --- | --- | --- |
| The page that is measured was asked for | 1559 (1493-1710) | 645 (475-662) | 646 (476-720) |
| Grey sign-in card | 1655 (1576-1813) | 1754 (1641-1792) | 1683 (1600-1709) |
| First words or pictures | 2459 (2135-2630) | 2177 (2017-2319) | 2193 (1893-2237) |
| The program had arrived / was compiled | - | 1793 / 1898 | 1795 / 1892 |

- So the Rust window is **not later but some 0.28 s earlier**, on each of the five machines. The present window may already show its card in its
  first load, which this does not see.
- **What takes the time is the first answer**: Relay is asked for the page after 0.65 s and gives it 0.8 to 1.2 s later (run 51496435497, the
  `timeline` lines in the logs). Until then nothing of ours has run. Later requests are answered in about 10 to 60 ms. Why the first one
  takes that long: next point.
- Known since 25 December (run 51810292174, three machines, every step of a start written down): **the wait is in WebView2, not in Relay**. On a
  first start WebView2 is there after about 0.7 s and asks Relay for the page only 1 to 1.5 s later (twice after 14 s); Relay answers within
  2 ms. Answering files without the bridge and drawing without waiting for the screen changed nothing and were left out. A later start:
  Relay's own window 0.23 s, WebView2 made 0.70 s, page asked for 0.86 s, program asked for 0.92 s, server's data shown 1.65 s.
- **The program is compiled while it is read** in the real relay.exe: compiled about 60 to 105 ms after its last byte. If it arrived with a wrong
  content type, `measure-window.py` would stop with an error.
- Both windows show the same grey card first; it depends on nobody being signed in and is already fixed HTML in the page.

Tried on Windows and left out, because none of it helps there (middle of five machines):

| | Result |
| --- | --- |
| Grey card before the style sheet | Card 1683 against 1754, but later on two of the five machines; first words the same. On Linux 70 ms sooner |
| Program packed (7.7 instead of 21 MB, unpacked by the page) | First words 1628 against 1492 by the page's clock, later starts 1294 against 1240 (run 51492081523) |
| Program asked for only after the card, or without the lines that ask for files early | Card and first words the same within what the runs differ (run 51496435497) |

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
  30 to 45 ms at every start. It would not help on Windows either: the program is not what takes the time there ("The very first start").
- **`wasm-opt -Oz`** gave 19.5 instead of 20.0 MB and showed no clear difference in speed; `-O3` stays.
- **Left**: about 1 MB is `slice::sort` made for 200 types. The standard library has a small one (`optimize_for_size`), but then it has to be built with
  the program, which needs `RUSTC_BOOTSTRAP` and `rust-src` everywhere.
- **On Windows** see "In the real Relay on Windows": 25 and 21 MB start equally fast there within what the machines differ.

## A chat left open

25 December, Linux, release build, 153 members in the community, 12 s with nothing happening, processor time per second.

| | Before | After |
| --- | --- | --- |
| Page's process, chat open | 15.8 ms | 7.5 ms |
| Page's process, in a call | 27.5 ms | 21.7-24.2 ms |
| The whole community sent to the page | 102 KB every 5 s | when it changed, otherwise once a minute at most |

Rolling through 600 messages: about 60 pictures a second before the change, the longest gap 83 ms.
