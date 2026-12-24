#!/usr/bin/env python3
"""scripts/written.py [--missing]: how much of the needed source has a counterpart in Rust, counted in lines.

A source file counts as written when the Rust code names it (`From fluxer_app/...`), has a file of its name, or
defines what it is named after. That says nothing of whether all of it is there or right: compare.sh does.
"""
import json, os, pathlib, re, sys

data = json.load(open(os.path.join(os.environ.get('RW_HOME', '/tmp/rw/kit'), 'inventory.json')))
rust = {p: p.read_text() for p in pathlib.Path('crates').rglob('*.rs')}
text = '\n'.join(rust.values())
words, stems = set(re.findall(r'\w+', text)), {p.stem for p in rust}
stems |= {p.parent.name for p in rust if p.name == 'mod.rs'}
snake = lambda n: re.sub(r'(?<=[a-z0-9])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])', '_', n).lower()
total = done = ran = ran_done = 0
for part in data['packages'] + data['base']:
    lines = there = 0
    missing = []
    for f in part['files']:
        name = os.path.basename(f['f']).split('.')[0]
        known = name in words or snake(name) in stems or snake(name) in words
        lines += f['loc']; there += f['loc'] * known
        ran += f.get('live') or 0; ran_done += (f.get('live') or 0) * known
        if not known: missing.append((f.get('live') or 0, f['loc'], f['f']))
    total += lines; done += there
    print(f"{100 * there / max(lines, 1):4.0f} % of {lines:6}  {part.get('id', 'base')} {part['name']}")
    if '--missing' in sys.argv:
        for live, loc, f in sorted(missing, reverse=True)[:25]: print(f'        {live:5} ran of {loc:5}  {f}')
print(f'{100 * done / total:.1f} % of {total} lines; {100 * ran_done / ran:.1f} % of the {ran} that ran while the 404 screens were made')
