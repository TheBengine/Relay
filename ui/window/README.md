# The window in Rust

A side project: Relay's window without TypeScript. It shows the same page as
the present window (`ui/fluxer`, Fluxer's client with Relay's changes): the
same HTML elements, class names and CSS files, made by Rust instead of React.
Nothing here is part of the shipped app.

- `docs/DECISIONS.md`: what was measured and chosen, and why.
- `docs/PORTING.md`: how to carry a part over. Read it before writing code here.
- `docs/INVENTORY.md`: everything the window contains, in packages with sizes.
- `docs/STATUS.md`: what is done, per package.

| Crate | What it is |
| --- | --- |
| `rx` | observable state (instead of MobX) |
| `view`, `view-macro` | components, hooks, `jsx!`, events (instead of React) |
| `css`, `icons` | class names and icon paths, generated |
| `model` | ids, records, permissions, dates, texts: no browser needed |
| `markdown` | message text to a tree: no browser needed |
| `host` | requests, live connection, storage, Relay's own channel |
| `state` | stores, what live events do to them, commands |
| `ui` | buttons, scrollers, tooltips, popouts, menus, windows, forms, motion |
| `area-*` | the screens, one crate per package of the inventory |
| `app` | puts it together |

Derived from Fluxer's client (AGPL-3.0-or-later), see `ui/fluxer/NOTICE.md`.
