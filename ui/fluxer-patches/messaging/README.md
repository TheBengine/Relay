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
| `0003-speech-on-this-pc-only.patch` | `features/voice/utils/TtsSpeechUtils.ts` | "Speak message" and spoken notifications use only voices installed on this PC. WebView2 also lists online voices ("... Online (Natural)"), which send the decrypted text to a speech service. With no local voice the text is not spoken. |
| `0004-protection-marks.patch` | `features/messaging/records/MessagingMessage.ts`, `features/channel/components/UserMessage.tsx` | The message keeps the bridge's `relay` field (Fluxer's model drops unknown fields) and the header shows `RelayProtectionMark` beside the time: nothing for end-to-end encrypted messages, an open lock for messages sent without end-to-end encryption, and marks for recovered or unreadable messages. |
| `0005-composer-bars.patch` | `features/channel/components/ChannelTextarea.tsx` | `RelayComposerNotices` above the text box: why a message waits (device approval, key change, safety number review), and the consent bar when the owner turned off end-to-end encryption (keep encryption, accept and continue, details). |
| `0006-no-reverse-search-on-local-pictures.patch` | `features/ui/action_menu/items/ReverseImageSearchMenuItems.tsx`, `features/ui/action_menu/items/SearchMenuData.tsx` | "Reverse image search" is left out for pictures served from the window's own local address (decrypted files), which a search engine cannot open. A link preview's picture keeps it: its link is the public one. |
| `0007-one-queue-per-conversation.patch` | `features/messaging/state/MessageQueue.tsx` | Fluxer sends all messages through one line of at most five. Relay's core holds a message while its server is away or its keys are being set up, and sends it by itself afterwards. Each conversation gets its own line, so a waiting message does not hold back the others, and it has room for 50. |
| `0008-polls-need-two-answers.patch` | `features/messaging/hooks/usePollDraft.ts`, `features/messaging/components/modals/poll/PollForm.tsx` | A Relay poll has 2 to 10 answers and no two alike. Fluxer's form accepts a single one; the bridge would refuse it after the form had closed. The form says so instead. ("Create poll" itself is offered because the bridge answers `GET /experiments`, `messaging::polls::rollout`.) |
| `0009-ask-again-after-a-new-session.patch` | `features/messaging/commands/MessageCommands.tsx` | When Relay starts, the window asks for the open channel and may get a new session before the answer. Fluxer then clears the messages and asks again, but let the old request stand in for the new one, and threw its answer away. The channel then stayed empty until the next new session, also for new messages. `ui/fluxer/relay/messaging/RunningFetches.ts` keeps the two apart. |
| `0010-forwarding.patch` | `features/messaging/components/modals/ForwardModal.tsx`, `features/app/components/dialogs/shared/UseForwardDestinations.ts` | `RelayForwardProgress` says that the files are on their way when a forward takes more than a second, and the button shows it. `RelayForwardNotice` says that an end-to-end encrypted message is about to go to a community without that encryption. Relay makes link previews itself, so a forward does not ask for the right to embed links. |
| `0011-messages-in-line-are-kept.patch` | `features/messaging/state/MessageQueue.tsx` | A message behind one that waits is also given to Relay (`?relay_in_line=1`), which keeps it on the PC and sends it after a restart. |

Not patched, on purpose:

- "Translate" and "Search with ..." in the message menu open the selected
  text in the user's own browser. That is the user's explicit choice, like
  copying text, so they stay.
- The hold-to-record button (`features/channel/components/VoiceMessageRecorder.tsx`)
  shows only in Fluxer's mobile layout, which Relay's desktop window does not
  use.

New TypeScript of ours in `ui/fluxer/relay/messaging/` (copied to
`fluxer_app/src/relay/messaging/`, imported as `@app/relay/messaging/...`):
`RelayClips.ts` (voice message recording), `RelayMessaging.ts` (MobX store for
send waits and the community's encryption standing, fed by the events
`messaging.sendWait` and `messaging.protection`), `RelayProtectionMark.tsx`,
`RelayComposerNotices.tsx`, `RelayMessaging.module.css` and
`RunningFetches.ts` (which requests for messages are still running). They use
`@app/relay/host/RelayHost` and `@app/relay/screens` from the Relay-only
features branch.
