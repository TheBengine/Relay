#!/bin/bash
# start.sh <web folder>: fresh server, fresh people, driver on 53111
cd /tmp/rw/inventory/rig; ./up.sh "$1"; export NODE_PATH=$(npm root -g)
nohup node drv.js > run/drv.log 2>&1 & echo $! >> run/pids
for i in $(seq 60); do grep -qE 'ready|Error' run/drv.log && break; sleep 1; done; cat run/drv.log
