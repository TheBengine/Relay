# Status

| Part | Owner | State | Differs / not tried |
| --- | --- | --- | --- |
| `rx`, `view` | lead | works; `scripts/test-view.sh` | |
| `router` | lead | works; `pages` in `scripts/test-view.sh` | not driven by the window's own table yet |
| `css`, `icons` | lead | generated, 669 style files, 264 icons | icons drawn but not compared yet |
| comparison | lead | the present window against itself: 11 `friends/` screens, no pixel differs | other areas not run from the new setup |
| `base`, `host` | server connection | texts, permissions, numbers, dates, constants, wire types, the live events | dates through `Intl` not run in a browser yet |
| `ui-base` | scrolling and popups | focus ring, scroller, virtual list, placing, keyboard mode, accessibility settings: compared | popups' hover and dismiss, drag and drop not compared; motion shows only the end state |
| `ui` | buttons and menus | buttons, text fields, switch, avatars: 22 of 23 scenes the same as the original in `gallery/run.sh` | |
| `state` | | `slots!` only | |
| `markdown` | message text | parser and tree; the same as the TypeScript for 30,000 made-up texts | nothing drawn yet |
| `editor` | | | |
| P1 to P16 | | | |
