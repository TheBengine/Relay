# Working on this

## Start

```bash
cd ui/window && scripts/setup.sh                       # a fresh cloud container is ready in about two minutes; safe to run again
export RW_HOME=/tmp/rw/kit NODE_PATH=$(npm root -g) CARGO_INCREMENTAL=0
scripts/window.sh                                      # builds the window into dist/window
scripts/compare.sh friends/ --web dist/window          # drives it beside the saved screens
```

`$RW_HOME/src` is the present window's source, and what it does is right, even where it looks odd. Read `CHOICES.md` for the crate you change, `PORTING.md` before
you carry something over, and `FOLLOWING.md` when the present window has changed.

`CARGO_INCREMENTAL=0` matters: without it `target/` fills the disk of a container (34 GB).

## Where to look

- Each Rust file says at its top which file of the source it is written from: `grep -rn "From fluxer_app/src/.*MemberListItem" crates`.
- An area never uses another area. What one opens in another goes through a slot in `crates/state/src/slots/`; the owner fills it in its `register()`.
- What two areas draw is in `shared`; what needs no store is in `ui`; what `ui` itself needs is in `ui-base`. Look there before you write something:
  several things were once written twice.
- `python3 scripts/unused.py` finds public things nobody uses, which the compiler does not tell; `--slots` slots nobody fills or asks.
  `python3 scripts/unused_built.py`, after `scripts/window.sh`, finds what is not in the built program.
- `python3 scripts/files.py P3` lists the files of a package of the inventory, `python3 scripts/written.py` how much of each is written.

## Checks, from quick to slow

| What | How | Time |
| --- | --- | --- |
| Does it build, without warnings | `cargo check --workspace --target wasm32-unknown-unknown`, `cargo check --workspace --tests` | 1 min |
| British texts, as the present window has | `python3 scripts/british.py --check` | seconds |
| Rules without a browser | `cargo test --workspace` | 4 min |
| One control beside the original | `gallery/run.sh button/` (a scene is in `gallery/original/scenes`, `crates/gallery/src` and `gallery/steps`) | seconds |
| `view` | `scripts/test-view.sh` | 1 min |
| `ui-base` beside the original libraries | `scripts/test-ui-base.sh` | 2 min |
| Shortcuts and emojis beside the source | `scripts/build.sh tests-keys && node tests-keys/run.mjs`, `node tests-emoji/run.mjs` | 1 min |
| Connection and stores against a real server | `tests-host/run.mjs`, `tests-state/run.mjs` (how: top of each file) | 1 min |
| Whole screens | `scripts/compare.sh <area>/`; both windows drawn anew: `scripts/compare-live.sh <area>/` | 5 s a screen |
| Requests, keyboard, random use, several people | `COMPARED.md` says how | 10 min and more |
| Everything on GitHub | change `compare/RUN`, `[compare]` in the last commit's message | |
| Windows | `STATUS.md`, "In the real Relay on Windows" | 20 min |

Traps: some gallery scenes and tweens fail now and then under load, so run one that fails again alone. The saved screens were taken in one long run, so run a whole
folder, not one screen, and give each run its own `RIG_PORT` when several run at once. At Christmas and other holidays the page has one class more.

## Rules

- Only `ui/window/` changes, and the workflows `rust-window-*.yml`. Nothing here goes to `main`, into the shipped app or onto a test PC.
- No pull requests: each would start the shipped app's Windows checks. The branch where everything is joined is `claude/project-thread-is0v05`.
- Several at once: each on a branch of its own; merge the joined branch before every push, push small steps, and tell whoever joins. `scripts/join.sh <branch>...` joins.
- When you change what is true in `STATUS.md`, `CHOICES.md` or `COMPARED.md`, correct the line that is there.
