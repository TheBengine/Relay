# Relay for Android

An app of its own in this folder. The source of the Windows app is not changed.

The app is Relay's own core (Rust: sign-in, encryption, messages, calls) built
as a library for the phone, and a small app around it (Kotlin: the window, the
key store, notifications, files). The window shows Relay's interface in its
layout for phones, inside Android's own browser surface (System WebView). The
layout comes from [Fluxer](https://github.com/fluxerapp/fluxer) (AGPL-3.0), like
the rest of that interface.

| Folder | What |
|---|---|
| `app/` | The Android app |
| `patches/` | What Android needs changed in the shared source |
| `files/` | New files for the shared source: `src/android` in relay-client, and `vendor/android`, stand-ins for crates Android has no version of |
| `scripts/` | Building and trying |

## How the parts talk

- The page is at `http://relay.localhost`. `Page.kt` hands each request to the
  core (`Core.request`) and gives back its answer. No port is opened.
- Android shows an app a request without its body, so `page.js` sends the body
  ahead over the page's message channel.
- The gateway and `relay.invoke` use the same channel (`Core.page`, and
  `asked("page")` back).
- The core asks the phone for things through `phone::ask`, which ends in
  `Phone.asked`. A question may wait for the person; it comes from the core's
  threads, never the window's.
- Saved sign-ins and keys are files locked with a master key, which the phone's
  key store locks (`MasterKey.kt`, `vault.rs`).
- The connection between homes (`iroh-helper/`) is the same separate program as on
  Windows. Android runs a program only from the app's library folder, so it is
  packed as `librelay_iroh.so`.
- The core lives as long as the process. `ConnectionService` keeps the process
  while the window is away.

## Messages while the window is away

- While the window is in front, the page tells what is new, as on Windows. When it
  is away its scripts stand still, so the core decides itself (`alerts.rs`), by the
  same rules (`alert_rules.rs`): all, only mentions or nothing, muted places, and
  only mentions where a community says nothing. The window's own switch for
  notifications counts too.
- Each chat has one notification, which grows. A tap opens the chat, also when
  Relay has to start first. Reading the chat, here or on another device, takes the
  notification away.
- `ConnectionService` keeps the connection while somebody is signed in. Android
  starts it again after ending it, after the phone starts and after an update. How
  far each server was read is kept, so what came meanwhile is told then (at most
  300 changes back).
- `Awake.kt`: a change of network makes the core connect again at once, and the
  helper look for a new way. Every 15 minutes an alarm lets the core check that the
  connection still lives, because its clocks stand still while the phone sleeps.
- At the second visit Relay asks once to be left out of Android's battery saving.
  Without that, a sleeping phone may hold messages back.
- There is no push service: messages come over Relay's own connection, which costs
  battery. The server sends a sign of life every 15 seconds and iroh its own, and
  each wakes the phone. Some makers' phones stop apps whatever they ask for.
- Somebody who stops Relay under Android's settings gets nothing until they open it.

## Calls

- The core records and plays (cpal, `patches/sound.patch`). `call.rs` tells the app
  when a call begins and ends; `Sound.kt` makes it a call for Android and picks
  the earpiece, the speaker or a headset. The person changes it in Relay's list of
  output devices.
- The core never waits for the question about the microphone. It plays the others
  meanwhile and opens the microphone when the answer comes.
- `CallService` keeps a call going without a window. Android gives it the microphone
  and the camera only if the call began while Relay was seen, so a call that is
  answered on a locked phone goes through `CallActivity`.
- `Ringing.kt` rings for a private call. Answering presses the button of the page
  (`page.js`), so that the page knows of the call like of any other.
- `Camera.kt` hands the camera's pictures to `camera.rs`. The pictures of a call go
  to the page as binary messages (`pictures.rs`), which `page.js` shows it like
  the shared memory of Windows.
- `Screen.kt` shares the phone's screen or one app. Android asks the person each
  time, and the answer goes to the core and not to the page, which may stand still
  by then. The pictures (`screen.rs`) come as large as they are sent, at most 30 a
  second, and follow when the phone is turned. What the shared apps play goes along
  from Android 10 on, but never a call or Relay itself. One answer lasts until the
  call no longer wants the screen, so a lost connection asks nobody again. The
  person's own tile shows no picture of it: that would be the screen in itself.

## The screens

The interface is the same as in the window on a PC. It knows that it is on a
phone because only the app gives its page `relayHost`; `ui/fluxer/relay/host/RelayPhone.ts`
turns that into `onPhone` and, for styles, `html[data-relay-phone]`. Without it
nothing here has any effect.

- **Words.** `RelayPhoneWords.ts` says phone where Relay's texts say PC or
  Windows, and leaves out parts of panels that need a PC. It never touches what
  a person wrote. Whole settings tabs are left out in `RelayPhone.ts`, sections in
  `RelayHidden.ts`. Updates is one of them until the app can update itself.
- **Back button.** `MainActivity` asks the page (`__relayBack`, `phoneBackSteps.ts`):
  it closes what lies on top, then goes to the list of channels, then to the first
  screen. With nothing left to go back from, Relay leaves the screen but runs on.
- **Status bar.** The page sends its colour (`phoneSurround.ts`, `surround #rrggbb`);
  the app fills the strips above and below with it and picks light or dark icons.

## What Android refuses an app

Hard links, file locks through Rust's standard library, and looking at the folders
above the app's own (which hang below links). `own_files.rs` has the other way;
use it when shared code does one of these. Programs outside the library folder do
not start. The microphone and the camera need a question to the person first.

## Building

    android/scripts/build.sh BUILD web.zip            # for a phone
    RELAY_KIND=debug android/scripts/build.sh BUILD web.zip x64   # for an emulator
    android/scripts/try.sh APK relay-server OUT       # on a running emulator

`try.sh` also runs `away.py`, which tries the notifications.

`scripts/build.sh` names what it needs. The workflow "Relay for Android" does all
of it and keeps the package and pictures of each step; the log of the test has small
copies of the pictures. A change of the test alone uses the package made before.

To change the shared source: `scripts/assemble.sh WORK` makes a work copy, edit
there, `scripts/save.sh WORK` writes `patches/` and `files/` back. When shared
source changes under a patch, `assemble.sh` names the patch to follow up. Files
in `app/` and `scripts/` are edited here, not in the work copy.

## Signing

`app/tryout.p12` signs copies to try. Everybody can read it, so those have a name
of their own (`…relay.tryout`). A released Relay needs a private key that is never
in this repository.
