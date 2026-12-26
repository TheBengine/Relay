# Changes from going through every screen

These patches are applied last (`window` sorts after the other areas), so they
may touch lines the other areas changed. Each place is marked
`// relay-patch: <reason>`.

| Patch | What it does |
|---|---|
| `001-hide-what-relay-has-not.patch` | Leaves out what Relay cannot do, and mends what only worked on Fluxer's servers |
| `002-password-and-devices.patch` | Password change, the list of signed-in devices and Enter in dialogs |
| `003-letters-typed-at-once.patch` | Letters typed right after opening the quick switcher, a list with a search field or a message for editing are kept |
| `004-calls-between-friends.patch` | Calls are offered only to friends; the call buttons in a conversation with anyone else are grey and say why |
| `005-calls-that-ring.patch` | While a call rings the window waits as long as Relay does; declined, it stops at once; hanging up, mute and deafen reach Relay before the call is up; a friend in another call is named as such (`relay/voice/RelayCallAttempt.ts`) |
| `007-drafts-stay.patch` | Fluxer's one-time clean-up of old storage deleted the drafts of every channel that was not known yet, so all of them when a server was slow at that start |
| `008-notifications-and-start.patch` | Notifications are on until somebody switches them off (they were off, and nothing said so); the start screen no longer shows the page's own address inside the PC |
| `006-files-on-a-slow-connection.patch` | The window has no time limit of its own for a file Relay is still sending or loading, and shows Relay's reason when a file is refused instead of sending it a second time |
| `009-phone.patch` | Only on a phone (`relay/host/RelayPhone.ts`): the language, no way to make a server, no empty cards, room for titles and low dialogs. The window on a PC stays as it is |

**Hidden features** go through `relayOffers('<name>')` in
`ui/fluxer/relay/guild_admin/RelayGuildAdmin.ts`. It always answers no; the names
(`RelayMissing`) say what is missing. When Relay gets one of them, remove its
name and the type check shows every place that hid it. Shortcuts without a
function are listed in `ui/fluxer/relay/host/RelayKeybinds.ts`.

**Files.** The window refuses downloads, so saving a picture or file goes through
`ui/fluxer/relay/host/RelayFiles.ts` to `files.save`, which opens Windows' own
"Save as" (`fluxer_bridge/messaging_files.rs`).

**Why something was refused.** Fluxer's dialogs only say "Something went wrong".
`ui/fluxer/relay/host/RelayReasons.ts` keeps Relay's own sentence from the last
refused request, and the dialog or toast that follows within two seconds shows it.

**Encryption marks in calls** come from
`ui/fluxer/relay/voice/RelayCallEncryption.ts`: a call in a community without
end-to-end encryption, or in a direct conversation there, shows no lock.

**Try it.** `scripts/test-web-ui.py` starts the built interface against a real
server in a real browser: sign in, read and send a message, join and leave a
call, open the settings.
CI runs it as "New UI starts and signs in".
