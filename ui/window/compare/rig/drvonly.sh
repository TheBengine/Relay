#!/bin/bash
# restart only my driver (by its recorded pid), keep server and data
cd /tmp/rw/inventory/rig; export NODE_PATH=$(npm root -g); [ -f run/drvpid ] && kill $(cat run/drvpid) 2>/dev/null; [ -f run/drvpid ] && tail --pid=$(cat run/drvpid) -f /dev/null
nohup node drv.js > run/drv.log 2>&1 & echo $! > run/drvpid; echo $(cat run/drvpid) >> run/pids
for i in $(seq 60); do grep -qE 'ready|Error' run/drv.log && break; sleep 1; done; cat run/drv.log
