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
- The core lives as long as the process. `ConnectionService` keeps the process
  while the window is away.

## Building

    android/scripts/build.sh BUILD web.zip            # for a phone
    RELAY_KIND=debug android/scripts/build.sh BUILD web.zip x64   # for an emulator
    android/scripts/try.sh APK relay-server OUT       # on a running emulator

`scripts/build.sh` names what it needs. The workflow "Relay for Android" does all
of it and keeps the package and pictures of each step.

To change the shared source: `scripts/assemble.sh WORK` makes a work copy, edit
there, `scripts/save.sh WORK` writes `patches/` and `files/` back. When shared
source changes under a patch, `assemble.sh` names the patch to follow up. Files
in `app/` and `scripts/` are edited here, not in the work copy.

## Signing

`app/tryout.p12` signs copies to try. Everybody can read it, so those have a name
of their own (`…relay.tryout`). A released Relay needs a private key that is never
in this repository.
