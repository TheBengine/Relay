#!/usr/bin/env python3
"""scripts/licences.py <out file>: the licences of every library that is compiled into this window."""
import json, pathlib, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
meta = json.loads(subprocess.run(['cargo', 'metadata', '--locked', '--format-version', '1', '--filter-platform', 'wasm32-unknown-unknown'],
                                 cwd=ROOT, check=True, capture_output=True).stdout)
packages = {package['id']: package for package in meta['packages']}
nodes = {node['id']: node for node in meta['resolve']['nodes']}
seen, todo = set(), [package['id'] for package in meta['packages'] if package['name'] == 'app' and package['source'] is None]
assert todo, 'the crate app is not there'
while todo:
    here = todo.pop()
    if here in seen:
        continue
    seen.add(here)
    # Not what only tests or build scripts use.
    todo += [dep['pkg'] for dep in nodes[here]['deps'] if any(kind['kind'] is None for kind in dep['dep_kinds'])]

texts, missing = {}, []
texts[(ROOT / 'libraries/katex/LICENSE').read_text(encoding='utf-8').strip()] = ['KaTeX (MIT) https://github.com/KaTeX/KaTeX']
for package in sorted((packages[i] for i in seen), key=lambda p: (p['name'], p['version'])):
    if package['source'] is None and 'libraries' not in pathlib.Path(package['manifest_path']).relative_to(ROOT).parts:
        continue  # Ours: LICENSE and NOTICE.md.
    folder = pathlib.Path(package['manifest_path']).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(('LICENSE', 'LICENCE', 'COPYING', 'NOTICE', 'UNLICENSE')))
    title = f"{package['name']} {package['version']} ({package['license'] or 'see below'}) {package['repository'] or ''}".strip()
    if not files:
        missing.append(title)
    for file in files:
        texts.setdefault(file.read_text(encoding='utf-8', errors='replace').strip().replace('\r\n', '\n'), []).append(title)
with open(sys.argv[1], 'w', encoding='utf-8') as out:
    out.write("Libraries compiled into Relay's window, each with its licence.\n")
    if missing:
        out.write('\nTheir packages hold no licence file; the licence is the one named:\n' + ''.join(f'  {title}\n' for title in missing))
    for text, titles in texts.items():
        out.write('\n' + '=' * 78 + '\n' + '\n'.join(titles) + '\n' + '-' * 78 + '\n' + text + '\n')
print(len(texts), 'licence texts;', len(missing), 'packages without a file')
