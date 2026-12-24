# What it takes to ship this window

Nothing here is decided or built. It says what is missing between this folder and a Relay that people install, and how a person gets back to the
present window. State of 24 December 2026.

## Both windows in one Relay

- `web.zip` keeps the present window and gets ours beside it: `index-rust.html` and `assets/own-<hash>/`. 104 of the 109 grammar files for coloured
  code are byte for byte the present window's, so ours should point at those. Then it adds about 10 MB to the download, else about 60 MB.
- Relay's program (`crates/relay-client/src/web_shell.rs`, `Client::index`) chooses which page it gives out, from one key in `preferences.json`. The rest of
  the program stays as it is: address, core, storage and the browser profile are the same for both, and `tests-host/run.mjs` shows that the present window goes
  on with what ours stored (account, settings, drafts). That was tried on Linux; going to and fro is to be tried once with an installed Relay.

## The way back

1. **By itself.** The program already watches whether the page comes up (`watch`), loads it again once and then shows its recovery screen. With ours it would
   instead turn to the present window, write that down for this version, and say so in one line. The same after two panics (`crash.js` tells) within ten minutes.
2. **By hand.** A switch in the settings of both windows, "Use the new window". It takes effect at once by loading the page again; a call would end, so it asks first.
3. **When the settings cannot be reached.** The recovery screen gets a button, "Use the previous window".
4. A new version of Relay tries ours again only if the person had chosen it.

## Missing before that

- The program's part above, with tests, and a switch in the present window too. About one pull request.
- Building in CI: `scripts/window.sh` with a release build in `test-copy.yml` and the release recipe; the version goes into the page (`page.py` does it).
- Relay's own checks for both windows on every change: `test-web-ui.py`, `test-stay-signed-in.py`, `test-iroh-join.py` and `test-accounts-and-servers.py` pass
  with ours on Linux. The last needs one line: `host` must wait for "Continue as guest" or "Create server" before it looks at the address, which is
  `/channels/@me` for a moment in both windows.
- Licences: `NOTICE.md` names Fluxer; the Rust crates' own licences must be collected (none is, so far).
- As long as both exist, every change of the window is made twice (`FOLLOWING.md`).
- The workflows `rust-window-*.yml` and `compare/` must not come to main as they are.

## Not known until real people use it

A real microphone, camera and shared screen on Windows, a real graphics card, the tray, screen readers, and days of use. A sensible order is: off by default
in one release with the switch, on for whoever tries it, and on for everybody when a week has brought nothing.
