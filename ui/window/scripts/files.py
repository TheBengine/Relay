#!/usr/bin/env python3
"""scripts/files.py [<part>] [--all]: the parts of the inventory, or the files of one.

`P3` or a piece of a name ("markdown"). Per file: lines, lines that ran while the
404 screens were made, and functions that never ran. --all adds what was left out and why.
"""
import json, os, sys

data = json.load(open(os.path.join(os.environ.get('RW_HOME', '/tmp/rw/kit'), 'inventory.json')))
parts = {f"{p['id']} {p['name'].lstrip('0123456789 ')}": p for p in data['packages']}
parts |= {'base: ' + p['name']: p for p in data['base']}
asked = [a for a in sys.argv[1:] if not a.startswith('--')]
found = [n for n in parts if asked and (n.lower().startswith(asked[0].lower() + ' ') or asked[0].lower() in n.lower() and not asked[0][1:].isdigit())]
if not asked or not found:
    for name, part in parts.items():
        print(f"{part['needed']['loc']:7} {part['needed']['files']:4} files  {name}")
for name in found:
    part = parts[name]
    print(f"# {name}: {part['needed']['loc']} lines in {part['needed']['files']} files, {part['needed']['liveLoc']} ran")
    for f in sorted(part['files'], key=lambda f: f['f']):
        never = f.get('neverRan') or []
        print(f"{f['loc']:5} {f.get('live') or 0:5}  {f['f']}" + (f"   never ran: {', '.join(never[:12])}" if never else ''))
    for f in part.get('css') or []:
        print('  css ', f if isinstance(f, str) else f"{f.get('f')} {f.get('loc')}")
    if '--all' in sys.argv:
        for f in part.get('notNeeded') or []:
            print('  out ', f if isinstance(f, str) else ' '.join(str(v) for v in f.values()))
