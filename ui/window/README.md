# The window in Rust

A side project: Relay's window without TypeScript. It shows the same page as
the present window (`ui/fluxer`, Fluxer's client with Relay's changes): the
same HTML elements, class names and CSS files, made by Rust instead of React.
Nothing here is part of the shipped app.

- `docs/THREADS.md`: how to start, who owns what, in which order.
- `docs/PORTING.md`: how to carry a part over. Read it before writing code here.
- `docs/DECISIONS.md`: what was measured and chosen, and why.
- `docs/INVENTORY.md`: everything the window contains, in packages with sizes.
- `docs/STATUS.md`: what is done, per part.

| Crate | What it is |
| --- | --- |
| `rx` | observable state (instead of MobX) |
| `view`, `view-macro` | components, hooks, `jsx!`, events (instead of React) |
| `css`, `icons` | class names, file names and icons, written by `scripts/tables.py` |
| `base` | ids, permissions, dates, texts: no browser needed |
| `host` | requests, live connection, storage, Relay's own channel |
| `ui-base`, `ui` | scrolling, placing, motion; buttons, menus, windows, forms |
| `state` | stores, what live events do to them, commands, `slots` between areas |
| `markdown`, `editor` | message text; the text field |
| `area-*` | the screens, one crate per package of the inventory |
| `app` | puts it together |

`scripts/setup.sh` prepares a container, `scripts/window.sh` builds the window into
`dist/window`, `scripts/compare.sh friends/` compares it with the present one.

Derived from Fluxer's client (AGPL-3.0-or-later), see `ui/fluxer/NOTICE.md`.
