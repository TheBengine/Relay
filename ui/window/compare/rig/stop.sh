#!/bin/bash
# stops what up.sh started in RIG_DIR (recorded process ids only)
cd "$(dirname "$0")"; f=${RIG_DIR:-$PWD/run}/pids; [ -f "$f" ] && { for p in $(cat "$f"); do kill $p 2>/dev/null; done; mv "$f" "$f.stopped"; }; true
