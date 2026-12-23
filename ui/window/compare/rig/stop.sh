#!/bin/bash
# stops what up.sh started in RIG_DIR (recorded process ids only)
f=${RIG_DIR:-/tmp/rw/inventory/rig/run}/pids; [ -f "$f" ] && { for p in $(cat "$f"); do kill $p 2>/dev/null; done; mv "$f" "$f.stopped"; }; true
