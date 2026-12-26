**Relay for Linux, experimental.** The same app as on Windows: messages, calls, screen sharing, encryption and hosting. It has run on test machines only, so expect faults and tell us about them.

This version is separate from Relay for Windows. Windows PCs do not get it.

**Install**

Download the package for your system below, and open a terminal in the folder with the file.

- CachyOS and Arch: `sudo pacman -U ./relay-linux-x86_64.pkg.tar.zst`
- Ubuntu 22.04, Debian 12, Linux Mint 21 and newer: `sudo apt install ./relay-linux-amd64.deb`
- Others: unpack `relay-linux-x64.tar.gz` and start `relay/relay`. Relay then does not start with the PC and does not open invitation links.

Relay tells you when a newer version is out. Install it the same way. You stay signed in, and your settings are kept.

**Not as on Windows**

- There are no passkeys. Sign in with a password.
- Shared pictures are made by the processor, not by the graphics card.
- On Wayland the desktop asks which screen or window to share. To share an app's sound too, choose the app under Applications while it plays.
- Push-to-talk outside Relay's window needs a desktop with global shortcuts.

**Not tried yet**

- A headset, a camera and a graphics card in a real PC.
- Calls between two homes with a Linux PC in one of them.
- Push-to-talk, and turning other sound down while somebody speaks.
