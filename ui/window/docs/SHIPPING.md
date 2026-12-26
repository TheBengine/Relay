# How this window is shipped

Decided on 24 December 2026: from the version after 2.1.4 this window is the one Relay opens. The present window stays in the package as the way back.

## Both windows in one Relay

- `scripts/build-web-ui.sh` builds both; `ui/window/scripts/ship.sh` does this one (its tool versions stand there). `web.zip` holds the present window as before and
  beside it `index-rust.html` and `assets/own-<hash>/`. Pictures, sounds, fonts and the grammar files for coloured code are the present window's own.
  It adds about 8 MB to the download (23 MB unpacked). `--previous-only` leaves it out.
- `ui/pack.py` then leaves out what Relay never shows (`trim`): Fluxer's fonts for Chinese, Japanese and Korean (90 MB; Windows' own are used, the
  style sheets stay because the page asks for them by name) and the noise removal for the browser (Relay does that itself). `archive` puts the
  WebAssembly files into `web.zip` unpacked: some hundred of them are nearly alike, and the installer's own packing sees that only when they are
  not packed already.
- `NOTICE-libraries.txt` in the package holds the licences of the Rust libraries (`scripts/licences.py`).
- Relay's program chooses the page (`crates/relay-client/src/window_choice.rs`, `web_shell.rs`). The choice is a file of its own in the settings folder,
  `window-choice.json`: `previous` (the person's wish), `failed` (the version whose new window did not work) and `cut_off` (Relay was ended before the window was up; the first time counts for one start only). Address, core, storage and browser profile are the
  same for both, so sign-in, settings and unsent drafts stay.

## The way back

By itself, with nothing to click (`page_watch.rs`), written down for this version; the next version tries the new window again:

- the page is empty for 30 seconds after the browser began to load it (60 seconds when it never does), or says after its start that it failed (4 seconds);
- it was up and is gone: loaded once more, and back at the second time within ten minutes;
- the browser says twice within 30 seconds that the page does not answer;
- Relay is closed while the window has been empty for five seconds, or two starts in a row did not come up.

By hand: Settings, Advanced, "Relay's window" in both windows (asks first, because a call ends); the menu of the icon by the clock, "Use the previous window";
and a button on the recovery screen.

## Checks

- `scripts/test-window-choice.py`: both ways with sign-in and draft kept, over a restart, and the way back from five kinds of damage. On every change on Linux
  (`ci.yml`), and in Relay's own window on Windows with one kind more (`test-copy.yml`, "Both windows on Windows", which also runs `scripts/try-window.py`).
- Relay's own four window checks run with this window and with the previous one (`ci.yml`). This folder's unit tests: the job "New window's own tests".

## As long as both exist

Every change of the window is made twice (`FOLLOWING.md`). Before the present window can go, its pictures, sounds, fonts and grammar files need a home here.
