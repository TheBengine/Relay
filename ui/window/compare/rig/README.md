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
