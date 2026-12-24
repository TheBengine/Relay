# A seeded community to compare on

- `up.sh <web folder>`: a fresh server (`RIG_PORT`, default 53100) and two windows, Alex on the next port and Mira on the one after.
  The same people, messages and order every time; data in `RIG_DIR`. `stop.sh` ends what it started, nothing else.
- `start.sh <web folder>`: the same, plus a browser that stays open. `./r <<'E' ... E` then runs Playwright code in it: `p` is
  Alex's page, `m` Mira's, `S.screens['friends/online'](p, {m})` goes to a screen, `await shot('name')` takes `shots/name.png`.
- `qa.py <web folder>`: nobody signed in, with a pretend account service and a Friends server, for `screens-account.js`.

Needs `$RW_HOME` (see `scripts/setup.sh`) and Xvfb on `:99`, which the setup starts.

`../random.js` uses both windows at random from a seed and keeps the steps before every panic, uncaught error or empty page
(`--replay <file> --last 20` does them again). On GitHub: write `<first seed> <how many> <minutes>` in `../RANDOM` and put
`[random]` in the last commit's message.

## Several people who know each other

- `people.py noor=<web folder> mira=<web folder> ...`: a Friends service and a window for each person; `noor2` is noor's second PC. Every person can have
  another client, so the present window and this one can write to each other. Its control port makes them friends, switches one PC off and on, or
  takes the service away (top of the file).
- `../../scripts/between.sh <name> noor=rust mira=present jonas=rust [-- --only dm/]` goes through `../steps-between.js` in all windows and keeps after every step
  what each of them shows, plays, notifies and asks for. `../../scripts/between-all.sh <name> <noor> <mira> <jonas>` does every part.
  `node compare/between-diff.js <name> <other name> --show` compares two such runs.

Both need `RIG_BIN`, the folder with `relay-server` and `relay-web` built from main. On Linux without the WebRTC SDK, in a checkout of main:
`cargo build -p relay-client --bin relay-web --no-default-features --features relay-client/web-ui-loopback,relay-client/qa-loopback-identity`, then
`cargo build -p relay-server --features relay-server/qa-loopback-identity`. Relay signs in on one fixed port, so runs at the same time wait for each other there.
Copy `dist/window` first and name the copy in `RUST_WEB` when something is built meanwhile.
