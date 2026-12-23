# Two people in the new window, in the cloud

Copy this folder to /tmp/rig. Needs a built interface (`scripts/build-web-ui.sh --out /tmp/webui2 --work /tmp/fxwork`),
`relay-server` and `relay-web` built into /tmp/rt (`cargo build -p relay-server -p relay-client --no-default-features
--features relay-client/web-ui-loopback --bin relay-server --bin relay-web`), and Xvfb on :99.

- `./up.sh /tmp/webui2` starts a seeded server and two windows, Alex and Mira. `SEED_PROTECTED=1` makes an encrypted community.
- `./r A <<'E' ... E` runs Playwright code as Alex (`M` = Mira). It presses Escape before and after, so keep a flow in one call.
- `await shot('t1')` takes a picture; `python3 sheet.py t1 t2` joins them into shots/sheet.png.
- `loop.sh` and `mkpatch.sh` turn a git copy of the patched client (/tmp/fxsrc) back into ui/fluxer-patches and rebuild everything in about 100 s.
