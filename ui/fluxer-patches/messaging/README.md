# Messaging changes to Fluxer's own files

Patch files against upstream Fluxer commit `506ff4b`, in `git diff` format
with paths relative to Fluxer's repository root. Each change in them is
marked `// relay-patch: <reason>`. When Fluxer's client is vendored under
`ui/fluxer/`, the foundation applies them there (`git apply <file>` from the
Fluxer root) and this folder goes away.

| Patch | Fluxer files (fluxer_app/src/...) | Why |
|---|---|---|
| `0001-polls-without-end.patch` | `features/messaging/utils/PollUtils.ts`, `features/channel/components/Poll.tsx`, `features/channel/components/MessageActionMenu.tsx`, `features/messaging/components/modals/poll/PollForm.tsx` | Relay polls stay open. The bridge sends a far-future `expiry` (Fluxer requires one); without the patch the poll shows millions of days left and its timer overflows `setTimeout`. The form hides duration, anonymous voting and answer emoji, which Relay's poll format does not carry; "End poll now" is hidden. |
| `0002-voice-messages-in-rust.patch` | `features/voice/components/VoiceMessageComposerModal.tsx` | The WebView has no microphone. The voice message window records through `ui/fluxer/relay/messaging/RelayClips.ts` (`clips.*` over `relay.invoke`), reviews and trims the take as Ogg Opus as before, and sends it as Relay's `.rvc` voice message, cut and encrypted in Rust. In a plain browser (no Relay core) it records as upstream does. |

Not patched, on purpose:

- Saving a file: Fluxer's page saves through an `<a download>` link to the
  file's `/media/attachments/...` URL. The window's download handler (wry)
  decides where it goes; the bytes there are already decrypted by Relay's
  core, so no Fluxer change is needed.
- The hold-to-record button (`features/channel/components/VoiceMessageRecorder.tsx`)
  shows only in Fluxer's mobile layout, which Relay's desktop window does not
  use.

New TypeScript of ours: `ui/fluxer/relay/messaging/RelayClips.ts` (imports
`@relay/host/RelayHost` from the Relay-only features branch).
