#!/bin/bash
# try.sh name... : run screens through the driver, picture each into shots/
for n in "$@"; do echo "const f=S.screens['$n'];if(!f)return 'no such screen';const t=Date.now();await f(p,{m});await shot('$n'.replace(/\//g,'_'));return '$n ok '+(Date.now()-t)" | ./r | grep -v '^$' | head -${L:-8}; done
