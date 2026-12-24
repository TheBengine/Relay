# The window in Rust

A side project: Relay's window without TypeScript. It shows the same page as
the present window (`ui/fluxer`, Fluxer's client with Relay's changes): the
same HTML elements, class names and CSS files, made by Rust instead of React.
Nothing here is part of the shipped app.

New here? Read in this order:

- `docs/STATUS.md`: what is there, how it was checked, and what is still to try.
- `docs/THREADS.md`: how to start, where things are, all checks, the rules.
- `docs/DECISIONS.md`: the big choices, what was measured, and why.

To look things up:

- `docs/CHOICES.md`: per crate, what was decided, left out, or differs.
- `docs/PORTING.md`: how a piece of TypeScript becomes Rust here. Read it before writing code.
- `docs/FOLLOWING.md`: how to take over what changes in the present window.
- `docs/COMPARED.md`: what was run beside the present window. `docs/MEASURES.md`: speed, memory, size.
- `docs/INVENTORY.md`: everything the present window contains, in packages P1 to P16 with sizes.

| Crate | What it is |
| --- | --- |
| `rx` | observable state (instead of MobX) |
| `view`, `view-macro` | components, hooks, `jsx!`, events (instead of React) |
| `css`, `icons` | class names, file names and icons, written by `scripts/tables.py` |
| `base` | ids, permissions, dates, texts: no browser needed |
| `host` | requests, live connection, storage, Relay's own channel |
| `ui-base`, `ui` | scrolling, placing, motion; buttons, menus, windows, forms |
| `state` | stores, what live events do to them, commands, `slots` between areas |
| `router` | addresses and moving between them |
| `shared` | what several areas draw |
| `markdown`, `markdown_ast`, `markdown_parser`, `editor` | message text; the text field |
| `area-*` | the screens, one crate per package of the inventory (P14 and P15 are both `area-calls`) |
| `app` | puts it together |
| `gallery`, `editor-page`, `ui-base-tests`, `tests-*` | pages for the checks; not part of the window |

`scripts/setup.sh` prepares a container, `scripts/window.sh` builds the window into
`dist/window`, `scripts/compare.sh friends/` compares it with the present one.

Derived from Fluxer's client (AGPL-3.0-or-later), see `ui/fluxer/NOTICE.md`.
