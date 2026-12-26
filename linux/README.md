# Relay for Linux

The Relay app for Linux PCs: the same window, calls, screen sharing, encryption and hosting as the Windows app. It is a project of its own in this folder. The Windows app's source is not changed by it.

## How it fits together

| Part | Where | What it is |
|---|---|---|
| Relay itself | `patches/`, `files/` | The shared Rust source of this repository, with the changes Linux needs |
| The window | `window/` | A small Electron program. Relay starts it, gives it the page and tells it what to show |
| Building | `scripts/` | Puts the source together, builds it and makes the packages |
| The package | `package/` | Menu entry, icon and the handler for `relay:` links |

On Windows, Relay shows its page in WebView2. Linux has no such part of the system that works the same everywhere, so Relay brings Electron. The page gets no Node and no network of its own: it talks to Relay over a private socket. The two programs speak JSON lines over a socket pair, and call pictures go through shared memory.

| Windows | Linux |
|---|---|
| Credential Manager | The desktop's password store (GNOME Keyring or KWallet) |
| WASAPI | PulseAudio, or PipeWire through its PulseAudio side |
| Windows.Graphics.Capture | X11, or the desktop's own picker on Wayland |
| Registry, scheduled start | `~/.config/autostart/relay.desktop` |
| `launch-stack.ps1`, `supervise-stack.ps1` | Relay itself, with `--host-stack` and `--supervise-stack` |
| Signed automatic updates | A notice of a new version; the person installs the package |

## Build

    linux/scripts/build.sh BUILD [web.zip]

The packages land in `BUILD/packages`. The workflow "Relay for Linux" does the same on Ubuntu 22.04, starts the installed package and keeps the packages with the run.

## Change something

    linux/scripts/assemble.sh WORK     # the source with the changes for Linux
    (change and build in WORK)
    linux/scripts/save.sh WORK         # back into patches/ and files/

When shared source changed under a patch, `assemble.sh` names the patch that no longer fits. The window program and the scripts are changed here directly.

## Install

    sudo apt install ./relay-linux-amd64.deb            # Debian, Ubuntu, Mint
    sudo pacman -U ./relay-linux-x86_64.pkg.tar.zst     # Arch, CachyOS

This works on Ubuntu 22.04, Debian 12 and Linux Mint 21, on newer ones, and on Arch and CachyOS. For other systems, unpack `relay-linux-x64.tar.gz` and start `relay/relay`; Relay then does not start with the PC and does not open invitation links.

## Publish an experimental version

Versions for Linux have releases of their own, tagged `linux-vX.Y.Z-experimental.N`. They are prereleases, so the download links and the update feed for Windows stay as they are.

1. Write what is new in `release-notes.md` and merge it.
2. Start the workflow "Relay for Linux" on `main` with the next number. It builds and tries the packages and puts them into a draft release that only maintainers see.
3. Publish the draft on GitHub, still marked as a prerelease. Relay on Linux then says that a newer version is out.

## Not as on Windows

- Passkeys: there is no Windows Hello. Sign in with a password.
- Videos are encoded by the processor, not by the graphics card.
- On Wayland the desktop itself asks which screen or window to share. It does not say whose window that is: to share an app's sound too, choose that app under Applications while it has sound open. Push-to-talk outside Relay's window needs a desktop that offers global shortcuts.
- Relay does not install updates by itself.
