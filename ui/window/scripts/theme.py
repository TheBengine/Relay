#!/usr/bin/env python3
"""Writes crates/ui-base/src/theme/theme_variables.txt: the variables a theme can set.

    python3 scripts/theme.py <src>

<src>  fluxer_app/src of the pinned client; its ThemeVariableManifest.ts is itself generated.

Lines are `name|kind|source|dark|light`; `light` is left out where both are the same. `#id|label` opens a group.
The result is checked in, so this only runs when the pinned client changes.
"""
import json, os, re, sys

text = open(os.path.join(sys.argv[1], 'features/theme/variables/ThemeVariableManifest.ts')).read()
value = r'("(?:[^"\\]|\\.)*")'
rows = [[json.loads(x) for x in row] for row in re.findall(
    r'\{name: %s, kind: %s, groupId: %s, groupLabel: %s, source: %s\}' % ((value,) * 5), text)]


def defaults(name):
    body = text.split(name, 1)[1].split('\n};', 1)[0]
    return {json.loads(k): json.loads(v) for k, v in re.findall(r'\n\t%s: %s,' % (value, value), body)}


dark, light = defaults('THEME_DARK_DEFAULT_VARIABLE_VALUES'), defaults('THEME_LIGHT_DEFAULT_VARIABLE_VALUES')
names = {row[0] for row in rows}
assert len(rows) == len(names) > 400 and names == set(dark) == set(light)
out, groups = [], {}
for name, kind, group, label, source in rows:
    fields = [name, kind, source, dark[name]] + ([light[name]] if light[name] != dark[name] else [])
    assert not any('|' in field or '\n' in field for field in fields)
    groups.setdefault((group, label), []).append('|'.join(fields))
for group, lines in sorted(groups.items()):
    out += ['#' + '|'.join(group)] + lines
path = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../crates/ui-base/src/theme/theme_variables.txt')
open(path, 'w').write('\n'.join(out) + '\n')
