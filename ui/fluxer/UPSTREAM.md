# Fluxer's client, as used by Relay

Relay's new interface is Fluxer's web client, built from a fixed version of
Fluxer's source with Relay's changes on top.

| | |
| --- | --- |
| Source | https://github.com/fluxerapp/fluxer |
| Commit | `506ff4b13bdfb99083528349f93ae8c495844063` |
| Licence | AGPL-3.0-or-later (the same as Relay) |
| Taken | `fluxer_app` and the `packages` it builds from, built unchanged except for the changes listed below |
| Not taken | Fluxer's name, logo and artwork. Relay keeps its own name, logo and default avatars. |

## Where Relay's changes live

- `ui/fluxer-patches/<area>/NNN-name.patch`: changes inside Fluxer's files,
  as `git diff` output with paths relative to Fluxer's repository root.
  Each changed place carries a `// relay-patch: <reason>` line. Patches are
  applied in the order of their full path.
- `ui/fluxer/overrides/`: whole files that replace a file of Fluxer's tree at
  the same path (Relay's logo and default avatars).
- `ui/fluxer/relay/`: TypeScript of ours. It is copied to
  `fluxer_app/src/relay/` and imported as `@app/relay/...`.

## Building

`scripts/build-web-ui.sh --out <folder>` fetches the commit above (or uses
`--source <checkout>`), applies the changes, builds the client and writes the
folder that `relay-web` serves (`--client <folder>`). It needs Node with
corepack, Rust 1.100.1 with the `wasm32-unknown-unknown` target and clang.

## Moving to a newer Fluxer

Change the commit here and in `scripts/build-web-ui.sh`, run the build, and
fix the patches that no longer apply. `docs/fluxer-bridge/` records which
parts of the client's behaviour the bridge relies on.
