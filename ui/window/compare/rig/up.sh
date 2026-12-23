#!/bin/bash
# up.sh <web folder>: a fresh community with the same people, messages and order. Server on RIG_PORT (53100),
# Alex's window on +1, Mira's on +2; data in RIG_DIR. Stops the previous one in the same RIG_DIR first.
cd "$(dirname "$0")"; export RIG_DIR=${RIG_DIR:-$PWD/run}; ./stop.sh; sleep .5; timeout 200 python3 -B seed.py "$@" | tail -n 60
