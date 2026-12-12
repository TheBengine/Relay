# Plan: Relay ships only the new window (remove the classic window)

Written 12 Dec 2026 for an AI agent that will carry it out. Repository:
`github.com/TheBengine/Relay` (default branch `main`, at `21c24b7` "Release
Relay 2.0.1" when this was written). Read the whole plan before you start.

## 1. Goal, in Benjamin's words and rules

Benjamin (owner, Danish, not a programmer) decided on 12 Dec 2026:

> "der skal ikke være en ting til at åbne det klassiske, den gamle version skal ikke være der."
> ("There must be no way to open the classic one; the old version must not be there.")
>
> "Det burde jo ikke være nødvendigt at skulle indtaste noget i app-data lige pludselig. ...
> en dum person kan åbne det her og logge ind og alt muligt. Det skal være nemt."
> ("Nobody should suddenly have to type things into app data. A non-technical person must be
> able to open this, sign in and do everything. It must be easy.")

So the finished result is:

1. `relay.exe` always opens the new (Fluxer-based, WebView2) window. There is no
   "Use the classic interface" setting, no `--classic` flag, no `RELAY_CLASSIC_UI`
   variable, no automatic fallback to the old egui window, and the old egui UI code is
   not compiled into the app or shipped in the installer.
2. Everything a person needs works in the new window, with no flags, no paths, no editing
   of files: first start, joining with an invitation, signing in to an existing server by
   its address with username + password, "Continue with my Relay account" (browser
   sign-in), hosting a server on this PC, and a PC-hosted server coming back after a restart.
3. The old egui UI stays available only in git history (tag `ui-egui-final` at `a984783`
   already exists on GitHub). Do not try to keep it buildable.

Standing rules from Benjamin (apply to all your work):

- Routine steps (builds, tests, branches, draft PRs) are pre-approved. **Ask Benjamin before
  merging, releasing, publishing, or anything hard to undo.** Work in draft PRs from `main`.
- **Relay must never open a console/terminal window** (client, helpers, installer, updater,
  scheduled tasks). CI guard: `scripts/check-no-console.py`; exceptions need a
  `no-console: <reason>` comment. Never use `powershell.exe -WindowStyle Hidden` in scheduled
  tasks (flashes); use `conhost.exe --headless powershell.exe ...`.
- The new window's text is **English everywhere** (decided 12 Dec), with 24-hour clock and
  day-month dates (WebView2 gets `--lang=en-GB`). Do not add Danish strings.
- Benjamin's user data is precious. `preferences.json` is **protected** on Windows
  (header `RLYPREF1` + DPAPI). Any code that reads or writes it must go through
  `crate::preferences_file` or `fluxer_bridge::media::prefs_get/prefs_set`. Never write a
  plain JSON file over it (on 12 Dec a bug like that wiped his settings).
- Tests on Benjamin's PCs: no unnecessary testing, one short test, and only after he says
  go. His build PC "Ben" builds in `D:\Projects\relay-build-targets` (WebRTC SDK in
  `D:\rw`). Never use `C:\Windows\System32` or `C:\Important\Projects`.
- Commit messages and PR text in English. Report to Benjamin in short, plain Danish.

## 2. How things work today (read these files first)

- `crates/relay-client/src/main.rs` – the `relay` binary. Startup order: installation
  check (`relay_protocol::installation::inspect_startup`, egui repair window
  `installation_recovery_ui.rs` if not ready) → invitation link parsing
  (`invitation_launch.rs`) → `url_protocol` register/unregister flags → single instance
  (`single_instance.rs`, forwards invitations to the running copy) → Start-with-Windows
  flags (`startup.rs`) → profile paths and data location → then
  `if CARGO_BIN_NAME == "relay-web" || web_shell::preferred(&args) { web_shell::run(launch) }`
  else the **classic window**: `eframe::run_native(... app::RelayApp::new ...)`.
- `crates/relay-client/src/web_shell.rs` – the new window. It is an **eframe/winit window
  that hosts a wry WebView2** and serves the Fluxer client from `web.zip` next to
  `relay.exe`. `preferred()` / `ordinary_start()` (lines ~114-250) decide classic vs new:
  classic when `classic_ui: true` in preferences, `--classic`/`RELAY_CLASSIC_UI`, any
  tool/test flag (`--capture`, `--profile`, ...), missing `web.zip`, or the mark file
  `web-window-failed` for this version (written at ~line 870 when the WebView could not
  open, with the text "...it will open in the classic window").
  Note: eframe/egui stay as the window host and `egui::Context` is used as a repaint/wake
  handle in `fluxer_bridge` and the network core. **Keeping the `eframe`/`egui` crates is
  fine; what goes is the classic UI built with them.**
- `crates/relay-client/src/fluxer_bridge/` – Rust side of the new window (the "core"
  that answers the Fluxer client). `relay_only_*.rs` are Relay-only screens: Rust
  "panels" (settings content) and "flows" (dialogs: `join`, `invite`, `host_setup`,
  `handover`, `relay_account`, `password_reset`, `sign_in`, `keep_place`).
  `crates/relay-client/src/relay_web/` holds panel builders.
- `crates/relay-fluxer-bridge/` – pure translation crate (Fluxer API ↔ Relay), tested on
  Linux. `people/auth.rs` parses the sign-in field as `name@host` (a bare name = last
  community; a host without scheme becomes `https://`).
- `ui/fluxer/relay/` – Relay's own TypeScript screens; `ui/fluxer-patches/<area>/*.patch`
  – patches applied to Fluxer's client (commit `506ff4b` of `fluxerapp/fluxer`).
  `scripts/build-web-ui.sh --out X --archive web.zip --work W` builds `web.zip` (Linux;
  needs `rustup target add wasm32-unknown-unknown` for toolchain 1.100.1, about 5 min,
  ~200 MB). `ui/fluxer/relay/host/methods.ts` is generated by
  `scripts/update-relay-methods-ts.py` from `crates/relay-fluxer-bridge/src/relay_host/methods.rs`.
- The classic window: `crates/relay-client/src/app.rs` (`RelayApp`, 5.7k lines) plus 76
  modules declared inside it with `#[path = "..."]` (about 54k lines: `settings_pages.rs`,
  `host_setup_ui.rs`, `admin_ui.rs`, `onboarding_ui.rs`, `chat_ui.rs`, ...), plus about 19
  top-level `*_ui.rs` files (`welcome_ui.rs`, `social_ui.rs`, `conversations_ui.rs`,
  `update_ui.rs`, `settings_ui.rs`, ...), and the native GUI fixtures
  (`*_native_fixture.rs`, `network_gui_fixture_tests.rs`). About 329 of the client's ~2,057
  tests live in the `app` tree.
- Installer and packaging: `deploy/windows/Relay.iss` (starts
  `relay.exe --wait-for-installer=<id>` after install/update; runs
  `--unregister-windows-startup` and `--unregister-invitation-protocol` hidden),
  `launcher/RelayLauncher.cs` (`Relay.exe` launcher), `scripts/build.ps1`
  (`-WebUiArchive` is optional today), `scripts/assemble-windows-payload.py` (`--web-ui`
  optional: "Without it the classic window opens."), `scripts/build-windows-installer.py`.
- Docs that describe the classic reserve: `docs/fluxer-bridge/extension-points.md`
  (section "Decided by Benjamin on 12 December 2026: ...classic window is the reserve"),
  `docs/fluxer-ui/relay-only-features.md` (inventory R1-R68 of Relay-only features and
  where they live), `GUIDE.md`, `README.md`.
- CI (`.github/workflows/ci.yml`): Linux runs server + `relay-fluxer-bridge` tests and
  clippy; Windows job "Client build and tests" runs `cargo test --locked -p relay-client`
  and `cargo check ... --features web-ui-loopback,web-ui-proof --bin relay-web`. The client
  only builds fully on Windows (WebRTC SDK via `scripts/prepare-webrtc.ps1`).
- Cloud/Linux proof of the new window: build `relay-web` with
  `--no-default-features --features web-ui-loopback` (needs `apt install libasound2-dev`),
  start a seeded `relay-server`, run `relay-web --client web.zip --loopback 47801` with
  `RELAY_CONFIG_DIR`, `RELAY_CRYPTO_DIR` (writable) and drive the page with Playwright.
  Block service workers in Playwright (`serviceWorkers: 'block'`). See `scripts/web-ui-proof.py`.

## 3. Bugs and confusions found on 12 Dec 2026 (context for the work)

1. **Fixed, merged (PR 42):** after an install/update the installer starts
   `relay.exe --wait-for-installer=...`; the chooser took that for a tool start and opened
   the classic window. Also PR 42 made the new window read/write the protected
   `preferences.json` (new module `preferences_file.rs`) and let the join dialog accept a
   plain server address and the Relay-account dialog offer "Host a server on this PC".
2. **Open, draft PR 45** (branch `claude/project-thread-ren1yc`, head `373f96d`, files
   `fluxer_bridge/mod.rs`, `relay_only_account.rs`, `relay_only_friends.rs`): in the new
   window "Sign in with my browser" / "Continue with my Relay account" never opened a
   browser, because `fluxer_bridge` called `open_url` on a headless
   `egui::Context::default()` that nobody reads. PR 45 adds `Core::open_in_browser`
   (ShellExecuteW). **Start from `main` after PR 45 is merged; if it is still open, ask
   Benjamin to merge it, or base your branch on it and say so in your PR.** Then grep that
   no other `open_url` on the core's repaint context remains in `fluxer_bridge/`.
3. **Confusing "Open your server":** Benjamin wanted to sign in to his own Linux server, but
   the route he found ("Host a server on this PC" → older servers list, title
   "Open your server") opened a *fresh local server on his PC*, which then said "Create the
   first account. It owns and manages this server." He almost created a second owner
   account on a server he did not mean. Hosting and signing in must be clearly separate
   (see Phase 2).
4. **"Access denied" when creating an account:** the server only lets the first account,
   or people with an invitation, sign up. The new window shows a bare error. It must say
   what to do ("You already have... sign in instead" / "Ask the owner for an invitation").
5. **Typing a server address in the sign-in field:** `name@host` turns `host` into
   `https://host`. Home servers are often plain `http://` (for example a Tailscale address
   with port 4580), so this silently fails. The person should never need to know about
   `name@host` at all.
6. Benjamin's Linux server was on 0.10.0 when he tried 2.0.1 (another thread was updating
   it). The client should say plainly when a server is too old, instead of failing oddly.
7. Workaround that was given to him and must become unnecessary: starting
   `"%LOCALAPPDATA%\Programs\Relay\dist\relay.exe" --classic`.

## 4. Inventory: what only the classic window does today

Check each row on current `main` before you act (things move). "Where" = classic code to
read for the behaviour; reuse its non-UI logic, don't copy egui code.

| # | Behaviour only in classic | Classic code | What to do |
|---|---|---|---|
| G1 | **Starts this PC's hosted server again at Relay start** (`Command::RestoreLocal` / `Command::RestoreHandoverHost`), before any remembered login. The new window never sends these, so a server hosted on the PC stays off after a restart. | `app.rs` ~1806-1845 (`handover_runtime::remembered()`, `local_host::AppHost::load`, `managed-instance.json`) | **Must build.** Do the same at core start in `fluxer_bridge` (Relay-only area or foundation), once, before restoring sessions. Never start a server just because the person joined someone else's. |
| G2 | Hosting panel can stop the PC's server but not **start it again** (`Command::HostLocal`). | `app.rs` ~3600-3630, `admin_ui.rs` | **Must build:** "Start server" action in `relay_only_hosting.rs`. |
| G3 | **Tailscale**: join an invitation that needs Tailscale; host with Tailscale sharing (`Command::HostTailscale`, `pending_creation` plan); make the Tailscale access link for invites. New window says "...in the classic Relay window for now". | `routing_ui.rs`, `tailscale_connect.rs`, `host_setup_ui.rs` (~1580-1690), `server_creation.rs` | **Must build** (or ask Benjamin whether Tailscale can be dropped; recommend building, he uses Tailscale). Texts to remove: `relay_only_join.rs:758`, `relay_only_host_setup.rs:395,414,465`, `relay_only_flows.rs:469,474`. |
| G4 | **Passkey sign-in (Windows Hello)** (`Command::PasskeySignIn`, `Command::Passkey`). New window: "Passkeys are in the classic Relay window for now." | `app.rs` ~2047, `passkeys.rs`, `admin_ui.rs`, `authenticator_ui.rs` | **Must build** in the join/sign-in flow (`relay_only_join.rs:898`) and in account security (R57). |
| G5 | **First account of a new server from the Relay account** (host setup). New window says classic. | `host_setup_ui.rs`, `onboarding_ui.rs`, `central_account_ui.rs` | Build in `relay_only_host_setup.rs` (`relay_only_host_setup.rs:24,414`). |
| G6 | **Keep a copy of this community on this PC (replica)** (`Command::ReplicaToken`). | `replica_copy_ui.rs`, `replica_copy.rs` | Build as a card on the Hosts panel (`relay_only_hosts.rs:359`). |
| G7 | **Owner switch for guest join** (`Command::GuestAccess`, Server settings > Invites). | `admin_ui.rs` ~1599-1619 | Build in the server-admin Invites tab (guests are on by default; owner must be able to switch off). |
| G8 | **Game activity** scanner and its switch (`Command::SetGameActivity`). Desktop panel says the scanner runs only in classic. | `game_activity.rs`, `game_activity_ui.rs`, `relay_only_panels.rs:10` | Run the scanner from the core and add the switch to Privacy (R60). |
| G9 | **Start with Windows** switch (registered by `startup.rs`; `startup::initialize` already runs in `main.rs` before the new window). Desktop panel leaves it out. | `settings_pages.rs` advanced page, `startup.rs` | Add the switch to the Desktop panel (`relay_only_panels.rs` `desktop()`, `startup: None` today). Also fix `tray_available: false` there: the new window has a tray icon. |
| G10 | **Invitation from the clipboard at the very first start** (the download page copies the invitation; guest-join design). | `invitation_clipboard.rs`, `app.rs` | Build: at first start with no saved community, read the clipboard once; if it holds a valid invitation, open the join flow with it filled in. |
| G11 | **Guest place resumes at start** (`guest_join::resume_at_start`). | `app.rs` ~1861, `guest_join.rs` | Verify the new window reopens a guest's community after restart; build if not. |
| G12 | Remembered login restored at start (`RememberSession`, `central_account.resume`). | `app.rs` ~1846, `settings_pages.rs:655` | Verify after restart with "remember me": the person lands signed in. `relay_only_account.rs:365` resumes the Relay account; check community sessions too. The "Remember my login" switch must exist (This PC panel). |
| G13 | Finding a server on the local network / LAN pairing code (`CreateLanPairing`, `RevokeLanPairing`). New join flow: "left out; an invitation is needed". | `lan_pairing_ui.rs`, `lan_discovery.rs`, `lan_host_ui.rs` | Ask Benjamin (recommend: leave out for now, invitations cover it). |
| G14 | Scheduled events in a community (R67). | `conversations_ui.rs` `events_page` | Ask Benjamin (recommend: leave out, note in PR). |
| G15 | Installation repair window when the install is broken (egui). | `installation_recovery_ui.rs` (66 lines) | Replace with a native Windows message box (same text, "Repair Relay" = open the installer download page), no egui UI. |
| G16 | Window when WebView2 is missing or fails: today marks `web-window-failed` and falls back to classic. | `web_shell.rs` ~114-170, ~866-880 | Replace (Phase 3): clear native message + one button that installs/opens Microsoft's WebView2 Evergreen installer, and the installer makes sure WebView2 is present. |
| G17 | Tool/QA starts: `--capture`, `--capture-panel`, `--size`, `--position`, `qa-automation` feature, native GUI fixtures, `scripts/test-discord-ui.py`, dev profiles (`--profile`, `scripts/dev_profile_core.py`, `scripts/dev-profile.ps1`). | `main.rs`, `app_update.rs`, `*_native_fixture.rs`, `qa_*.rs` | Delete the classic-only ones; keep `--profile`/storage overrides working with the new window; screenshots go through `relay-web` + `web-ui-proof` / Playwright. |
| G18 | Call alerts for people calls (decline / leave-and-answer / cancel switched call: `DeclinePeopleCall`, `LeaveAndAnswer`, `CancelSwitchedCall`), `PrepareWhisper`, join sounds (`FetchJoinSound`), taskbar badge (`taskbar_badge.rs`). | `private_call_ui.rs`, `call_switch_ui.rs`, `host_chat_ui.rs` | Verify each in the new window (voice area handles private calls in `fluxer_bridge/voice.rs`); build what is missing. |

How to re-check the inventory mechanically (run on `main`):

```bash
cd crates/relay-client/src
grep -rn -i "classic" fluxer_bridge relay_web web_shell.rs ../../../ui/fluxer
grep -ohE "Command::[A-Za-z]+" app.rs app_update.rs *_ui.rs settings_pages.rs | sort -u > /tmp/classic
grep -rohE "Command::[A-Za-z]+" fluxer_bridge relay_web web_shell.rs | sort -u > /tmp/new
comm -23 /tmp/classic /tmp/new   # network commands only the classic window sends
```

(Some results are egui window commands such as `BeginResize`; ignore those.)

## 5. Work, in order

Make one draft PR per phase (or one PR with one commit per phase if they are small).
Phases 1 and 2 must land before Phase 4 deletes the classic code, because Phase 4 removes
the last fallback.

### Phase 0 – set up

1. Branch from latest `main` (with PR 45 merged, see section 3.2).
2. Build and run the existing tests once to know the baseline: Linux:
   `cargo test -p relay-fluxer-bridge`, `cargo clippy -p relay-fluxer-bridge -p relay-fluxer-dev --all-targets -- -D warnings`;
   client tests run on Windows CI (`cargo test --locked -p relay-client`). Write the
   numbers down.

### Phase 1 – close the gaps (rows G1-G12, G18)

For each row: find the classic behaviour, move or reuse its non-UI logic, wire it in the
new window (Rust panel/flow in `fluxer_bridge/relay_only_*.rs`, or TSX in
`ui/fluxer/relay/` when a hand-built screen is needed), add a unit test for the logic, and
add a browser proof step where possible. Remove every "classic Relay window" sentence as
the feature lands. G1 (server comes back after restart) and G3-G5 are the most important
for Benjamin. If a row turns out too big, stop and ask Benjamin with a clear
recommendation rather than leaving "classic window" text behind.

### Phase 2 – easy first start and sign-in (Benjamin's "even a non-technical person")

Today the first screen is Fluxer's login page with an "email or username" field that
secretly expects `name@host`, plus "Continue with my Relay account" only when an account
service is configured. Change it so:

1. When no community is saved, the start screen (patch on Fluxer's `LoginPage.tsx`; Relay
   already patches it in `ui/fluxer-patches/relay_only/010-relay-account-start.patch` and
   `ui/fluxer/relay/screens/RelayAccountStart.tsx`) shows clear choices, in this order:
   - **Join with an invitation** → `join` flow (prefilled from the clipboard, G10).
   - **Sign in to a server** → a flow that asks for the **server address**, then username
     and password (and authenticator/passkey when needed). Reuse the join flow's address
     path from PR 42 (`relay_only_join.rs`: `CheckServer`, plain-http consent,
     `Command::Auth`). Accept what people paste: `1.2.3.4:4580`, `myserver.example`,
     `http://...`, `https://...`, a `relay://` or https invitation link. If no scheme is
     given, try https and then http (with the existing plain-http consent text), and say
     plainly which one worked.
   - **Continue with my Relay account** (when available).
   - **Host a server on this PC** → `host_setup` flow.
   Fluxer's own email/password form can stay below as "Sign in again" for a server the PC
   already knows (bare name = last community), but the label must not say "Email".
   Hide Fluxer's "Register"/"Forgot password" links unless they are wired to Relay.
2. Hosting and signing in never mix: the host flow's list of older servers on this PC must
   be titled e.g. "Servers hosted on this PC" with a line "This is a server running on this
   computer. To sign in to a server somewhere else, use Sign in to a server." A fresh
   server that has no owner yet must say "new, empty server" before offering
   "Create the first account".
3. Errors in words a person understands, with the next step: sign-up refused
   ("This server only lets people with an invitation create an account. If you already
   have an account, sign in."), server unreachable (address, port, firewall, "is the server
   running?"), server too old ("This server runs Relay X. Ask the owner to update it."),
   wrong password, and http refused.
4. Nothing anywhere asks the person to type a path, a flag, or edit a file.

### Phase 3 – remove every way to open the classic window

1. `main.rs`: replace the `if ... web_shell::preferred(&args)` branch and everything after
   it with an unconditional `std::process::exit(web_shell::run(launch))` on Windows. On
   other systems print one line ("The Relay app runs on Windows. Developers: relay-web
   --loopback") and exit, unless built with `web-ui-loopback`.
2. `web_shell.rs`: delete `preferred`, `ordinary_start`, `FAILED_MARK`, the `start_tests`
   module, `RELAY_CLASSIC_UI`, and the failure mark write. When the WebView cannot open:
   show a native message ("Relay needs Microsoft Edge WebView2. Install it, then start
   Relay again.") with a button that opens Microsoft's WebView2 download page through
   `ShellExecuteW`; no console window. When `web.zip` is missing or broken: a native
   message that says to reinstall Relay, with the download link.
3. Preferences: drop the `classic_ui` field (`app.rs` `Preferences`) and, once at start,
   remove a stale `"classic_ui"` key from `preferences.json` through
   `preferences_file` (never a plain write). Delete the `web-window-failed` mark file if it
   exists.
4. New window settings: remove the "Use the classic interface" switch and the
   "Quit Relay now" action (`fluxer_bridge/relay_only_panels.rs` `CLASSIC_UI`, `QUIT`,
   `desktop_action`, the `("desktop", CLASSIC_UI)` entry and its test).
5. `web-ui` must stop being optional for the shipped binary: `relay` always has it
   (default feature already; make `build.ps1` and `assemble-windows-payload.py` **require**
   `web.zip` and refuse to build a payload without it; update their help texts). The
   installer must refuse to install without `dist\web.zip`.
6. Installer (`deploy/windows/Relay.iss`): make sure WebView2 Evergreen Runtime is present
   (check the registry key `HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`
   / per-user equivalent; if missing, run Microsoft's bootstrapper silently, hidden, no
   console). Look up Microsoft's current guidance first; it changes.
7. The `relay-web` bin can stay as a developer entry (`test = false`) or be removed if
   `relay` with `web-ui-loopback` covers the same; keep CI's "New UI window builds" step
   working either way.

### Phase 4 – delete the classic UI code

1. **Move first, then delete.** These pieces of the `app` tree are used by the new window
   and must move to a non-UI home (for example top-level modules, without their egui
   drawing code):
   - `app::squads` (used by `relay_only_squads.rs`)
   - `app::host_setup_ui::Choice` and `app::server_creation` words/plan
     (`relay_only_host_setup.rs`)
   - `app::lan_host_ui::{Standing, helpers}` (`relay_only_hosting.rs`)
   - `app::help_ui::getting_started` (`relay_only_panels.rs`)
   - `app::host_ui::validate` etc. (`relay_only_hosts.rs`)
   - `app::admin_ui::access_check` (`relay_only_access.rs`)
   - `app::lan_profile` (`relay_only_settings.rs`)
   - `app::encryption_ui` summary helpers (`relay_web/e2ee.rs`)
   - `app::preference_writer` (`preferences_file.rs`)
   - `update_ui::Controller` and its `web_panel` (`relay_only_updates.rs`) – keep the
     controller and web panel, delete the egui drawing functions.
   - `central_account::Controller` (already top-level) – check it has no egui UI left.
   - Anything else the compiler names when `mod app;` is removed.
   Run `grep -rn "crate::app::" crates/relay-client/src/fluxer_bridge crates/relay-client/src/relay_web crates/relay-client/src/*.rs`
   to see the current list.
2. Remove `mod app;` and the classic-only modules from `main.rs`, then let the compiler
   lead: delete every module that only the classic window used (the 76 `#[path]` modules
   in `app.rs`, the top-level `*_ui.rs` files, `*_native_fixture.rs`,
   `network_gui_fixture_tests.rs`, `qa_automation.rs`, `qa_commands.rs`,
   `installation_recovery_ui.rs` after G15, `click_suppression.rs`, `accessible_input.rs`,
   etc.). Keep core modules (network, media, rtc, e2ee, community, local_host,
   invitation*, central_account, credential_vault, voice_*, audio_*, ...).
3. Tests: tests that check **non-UI logic** move with that logic and must keep passing.
   Tests that only check egui drawing or classic navigation go with it. In the PR, list
   the before/after test counts and which test files were deleted and why.
4. Remove the `qa-automation` feature and any `--capture`/`--capture-panel`/`--size`/
   `--position` handling in `main.rs`. Keep `--start-in-tray`, `--background` (if used),
   `--wait-for-installer=`, the `relay://` invitation argument, `--installation-status`,
   `--build-info`, `--register/unregister-windows-startup`,
   `--register/unregister-invitation-protocol`, `--profile` and storage-override
   variables.
5. Dependencies: remove crates only the classic window used (check `arboard`, `image`
   formats, `accesskit` feature of eframe, `winit` dev-dependency, `qa` features) with
   `cargo udeps`/careful grep; keep `eframe`/`egui` for the window host. Update
   `Cargo.lock` with `--locked` builds passing.
6. Scripts: remove or rewrite scripts that drive the classic window
   (`scripts/test-discord-ui.py`, `scripts/dev_profile_core.py`/`test-dev-profile.py`
   if they use classic flags, `scripts/launch-app.ps1` if it passes classic flags). Keep
   `scripts/check-no-console.py` passing.

### Phase 5 – texts and docs

- `grep -rni "classic" crates ui scripts deploy docs README.md GUIDE.md` must only find
  history (e.g. `docs/*-2026MMDD.md` logs) and unrelated words (e.g. "classic WM_PRINT").
- Update `docs/fluxer-bridge/extension-points.md` (replace the "classic window is the
  reserve" section with "relay.exe always opens the new window"),
  `docs/fluxer-ui/relay-only-features.md` (mark G-rows done), `GUIDE.md`, `README.md`
  (screenshots must show the new window), `docs/installation-recovery.md`.
- `invitation_launch.rs` text "Open Relay and paste the invitation in Join friends." must
  name the new window's real button.

### Phase 6 – verify

1. Linux/cloud:
   - `cargo test -p relay-fluxer-bridge`, clippy with `-D warnings`.
   - Build `web.zip` and `relay-web` (`--no-default-features --features web-ui-loopback`)
     and run a Playwright proof against a seeded local `relay-server` for:
     a. first start with an empty profile shows the four choices, no "Email" label;
     b. "Sign in to a server" with `127.0.0.1:<port>` (plain http) and an existing user
        signs in and shows the community;
     c. wrong password and "sign-up refused" show the friendly texts;
     d. join with an invitation (also prefilled from the clipboard);
     e. "Host a server on this PC" creates a server, first account, invite (use
        `RELAY_SERVER_PATH` + `RELAY_SERVER_DATA_DIR`);
     f. restart `relay-web` with the same profile: still signed in, the hosted server is
        running again (G1);
     g. settings contain no "classic" anywhere (search the page text).
     Save screenshots to share with Benjamin.
2. Windows CI green (client tests, "New UI window builds", no-console guard).
3. Packaging: `build.ps1` without `-WebUiArchive` must fail; with it, the payload has
   `dist\relay.exe` + `dist\web.zip` and no classic code (binary size should drop).
4. **Only with Benjamin's go:** one short test on Ben of an installed package
   (see `scripts/` and the release recipe: install into a test folder with a separate
   app id, start `dist\relay.exe` on a hidden desktop; it must show WebView2 children and
   never a console). Do not touch his real Relay profile.
5. Upgrade path: a profile from 2.0.1 with `"classic_ui": true` in `preferences.json`
   opens the new window, keeps all other settings, and the key is gone afterwards.

## 6. Traps already known

- `preferences.json` is protected; use `preferences_file` / `media::prefs_*` only
  (section 1). `media` refuses to write over a file it could not read; keep that.
- In the browser proof, block service workers (`serviceWorkers: 'block'`) or the page dies
  after sign-in in headless Chromium.
- `web.zip` must be rebuilt after any version change (`BUILD_VERSION`).
- Never run `rustfmt` on `crates/relay-server/src/discord_bridge/tests.rs` (mixed CRLF).
- `gh-pages/index.html` has CRLF line endings; keep them if you touch the site.
- The installed 1.0.0 updater must download the whole installer within 2 minutes and
  accepts installers up to 512 MiB; the 2.x installer is ~312 MB because of `web.zip`.
  Removing the classic code makes `relay.exe` smaller, which helps.
- Merges of the earlier UI PRs used merge commits; area branches share history.
- Do not change behaviour of the network core while deleting UI; if a core function is
  only called from classic UI, delete it only when nothing else needs it and tests still
  pass.

## 7. When you are done, report this

Write a short report (English is fine, Benjamin's reviewer will translate) with:

1. PR links and their state (draft/ready, CI result per job).
2. For every row G1-G18: done / left out (with Benjamin's decision) / still missing.
3. Lines and files deleted, test counts before/after, binary and installer size
   before/after.
4. What was tested where (cloud proof screenshots, Windows CI, Ben test if any).
5. Anything you had to guess, and open questions for Benjamin.
