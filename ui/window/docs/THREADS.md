# Working on this side by side

One thread per part, each in its own container and on its own branch. The lead
branch is `claude/project-thread-is0v05`; its thread ("Rewrite Fluxer's window
in Rust") joins everything.

## Start

```bash
git fetch origin claude/project-thread-is0v05 && git merge --no-edit FETCH_HEAD   # into your own branch
cd ui/window && scripts/setup.sh                                                  # about 15 seconds
export RW_HOME=/tmp/rw/kit NODE_PATH=$(npm root -g)
python3 scripts/files.py P3          # the files of your part
```

Read `docs/FOLLOWING.md` (keeping level with the present window), `docs/PORTING.md` and `docs/DECISIONS.md`, then your part of `docs/INVENTORY.md`.

## Rules

- Only `ui/window/` changes. Nothing here goes to `main`, into the shipped app or onto a test PC.
- No pull requests: each would start the shipped app's Windows checks. Push your own branch often;
  at every usable step tell the lead thread the commit and what now works (`message_thread`). It joins you within minutes.
- Merge the lead branch into yours before each such step and whenever you need something new from another part.
- Each file has one owner, listed below. A small missing thing in another crate: add it there in a commit of its own,
  so it joins cleanly. A larger one: tell its thread.
- Work through your part from what is seen first to what is rare, always with something that builds.
- What the source does is right, even if it looks odd. If the present window is broken somewhere, copy it and note it in `docs/STATUS.md`.
- Your part's lines in `docs/STATUS.md` say what is done, what differs and what was not tried. "Done" means compared.
- You may use as many agents inside your thread as help. The owner is asleep: decide, write the choice down, ask nothing.

## First round: the foundation (all at once)

| Crate | Part | Builds on | Notes |
| --- | --- | --- | --- |
| `base`, `host` | "gateway, storage, transport, i18n"; `date_utils`, `number_utils`, `limits`, `constants`, `snowflake` | `view` | `tr!` and dates/numbers as Luxon and `Intl` write them in en-GB; REST client with its retries and error answers; the live connection (hello, heartbeat, resume, op 14, reconnect screen states) from the wire to typed events; storage with the source's own keys, so both windows share settings; `relay.invoke`. The snapshot cache waits. Contract: `docs/fluxer-bridge/` in the repository root. **First step, within the hour: `tr!`, permissions, storage and the event enum, because everybody waits for these.** |
| `state` | "state of messages, channels, communities, people", "keybindings" | `base`, `host` | Records first (`User`, `Guild`, `Channel`, `Message`, `Role`, `Member`), then READY, then the stores in the order of the first screen: guilds, channels, users, members, permissions, presence, selection, messages, read states, sending queue, drafts, settings. Commands beside their stores. Owns `slots.rs`. |
| `ui-base` | from "ui primitives": `ui/motion`, `ui/scroller` + `ScrollManager`, `ui/tooltip`, `ui/popover`, `ui/hooks`, `ui/focus_ring`, `lib/overlay`, `accessibility/state`, `theme`, keyboard mode, roving focus, drag and drop, virtual lists | `view`, `css`, `host` | Behaviour of floating-ui (placing, flipping, shifting, following), of framer-motion and animejs as far as used (springs, `AnimatePresence`, layout), of react-dnd's HTML5 and keyboard backends, of `@tanstack/virtual`. |
| `ui` | the rest of "ui primitives", "icons" | `ui-base` | Begins with what stands alone: buttons, inputs, switches, sliders, avatars with their masks, badges, own icons, toasts; then modals, dialogs, context menus (as data), comboboxes, colour picker. Relay's own dialogs in `ui/fluxer/relay/components` too. |
| `markdown` | "markdown" | `state`, `ui` | The parser is Rust already (`$RW_HOME/src/packages/markdown_parser/rust`): use it as a library, no copy through JSON. Then plain text, highlighting (tree-sitter grammars must be loaded apart, never in the main file), dates, then the renderers as `state` grows. |
| `editor` | Lexical and `lexical/` of P7 | `view` | The text field: a model over `contenteditable` with selection, IME, undo, clipboard, spell check, chips, live marking. No Relay in it: P7 joins it to the composer. |

## Second round: the areas

One crate per package; they stand ready, empty, and `app` calls their `register()`:

P1 `area-frame`, P2 `area-channels`, P3 `area-people`, P4 `area-messages`, P5 `area-media`, P6 `area-actions`, P7 `area-composer`, P8 `area-pickers`, P9 `area-search`, P10 `area-profiles`, P11 `area-settings`, P12 `area-preferences`, P13 `area-community`, P14 `area-calls`, P15 `area-sharing` (empty: P15 is in `area-calls`, because it needs the voice engine), P16 `area-relay`.

`router` (lead) has the addresses: `router::Route`, `use_params`, `Link`, `transition_to`. The table of pages itself
is P1's (`area-frame/src/app/router/routes/`); pages of other areas come through slots, which P1 lists first.

Which can start when:

| After `state` and `ui` have their first screens | After P1, P2, P4 stand | After P11 / P14 |
| --- | --- | --- |
| P1 frame, rail (with P16's start page), P2 channel list, P4 message list, P14 call view | P3 friends and members, P5 media, P6 message actions and threads, P7 composer, P8 pickers, P9 search, P10 profiles, P11 settings frame | P12, P13, P16 settings pages after P11; P15 after P14 |
