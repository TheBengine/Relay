# The message list in motion

The same movements in two windows, with the scroll position and the visible messages written down at every painted frame.

```
python3 make.py                                  # once: 4000 messages, kept in /tmp/motion
python3 go.py 53700 $RW_HOME/web                 # the present window at 53701
python3 go.py 53720 <copy of dist/window>        # the Rust window at 53721 (build it with --release)
node mo.js 53701 slow,fast,late,incoming,edits   # and the same with 53721
node sum.js 53701-slow 53721-slow                # frames, jumps, gaps and where it ended
node bars.js 53701-unread                        # what the "new messages" bar said
```

Scenarios: slow, fast, late, incoming, edits, reply, pin, search, mention, fwd, resize, unread, unreadq (`RACE=ms` or `BURST=1`: more messages while it opens), unreadmark, away.
`WEB=<relay-web>` lets go.py take another relay-web. `NODE_PATH=$(npm root -g)` must be set. Stop with `RIG_DIR=compare/rig/run-<port> compare/rig/stop.sh`.

- Compare positions, not times: a page that arrives one wheel step later lands somewhere else in both windows. Repeat before believing a difference.
- The grey rows above the messages have random heights, so the list's whole height differs from run to run in both windows.
- A recording in requestAnimationFrame alone shows jumps that were never painted; mo.js reads after the paint.
