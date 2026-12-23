#!/usr/bin/env python3
"""Writes the tables the window shares with the present one: class names, files, icons.

    python3 scripts/tables.py <web-dev> <built window> <phosphor>

<web-dev>       a build of the present window that is not minified (its modules
                still carry their paths), for the class names and file names
<built window>  the built present window, to check that they are the same there
<phosphor>      the folder of @phosphor-icons/react, for the icon paths

The results are checked in, so this only runs when the pinned client changes.
"""
import collections, json, os, re, sys

dev, built, phosphor = sys.argv[1:4]
here = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'crates')
KEYWORDS = set('as break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self static struct super trait true type unsafe use where while async await box final macro override priv try typeof unsized virtual yield abstract become do gen'.split())
HEAD = '// SPDX-License-Identifier: AGPL-3.0-or-later\n// Written by scripts/tables.py. Do not edit.\n'


def ident(name):
    name = re.sub(r'\W', '_', name)
    if name[0].isdigit():
        name = '_' + name
    return 'r#' + name if name in KEYWORDS and name not in ('self', 'super', 'crate') else name


classes, files = {}, {}
for name in sorted(os.listdir(os.path.join(dev, 'assets'))):
    if not name.endswith('.js'):
        continue
    text = open(os.path.join(dev, 'assets', name), errors='replace').read()
    for found in re.finditer(r'\n"\./([^"\n]+)"\n?/\*!', text):
        path, body = found[1].split('?')[0], text[found.end():]
        end = body.find('\n"./')
        body = body[:end if end >= 0 else None]
        if path.endswith('.module.css'):
            table = re.search(r'var exports = (\{.*?\n?\});', body, re.S)
            if table:
                classes[path] = {key: value for key, value in re.findall(r'^  "([^"]+)": (.*?),?$', table[1], re.M)}
        elif re.search(r'\.(mp3|ogg|png|svg|webp|avif|onnx)$', path):
            url = re.search(r'\+\s*"(assets/[^"]+)"', body)
            if url and os.path.exists(os.path.join(built, url[1])):
                files[path] = '/' + url[1]



def words(value):
    """A class of the file itself, then what it `composes`, which may stand in another file."""
    out = []
    for own, path, key in re.findall(r'"([^" ]+module__[^"]+)"|__webpack_require__\("\./([^"]+)"\)\["([^"]+)"\]', value):
        out += [own] if own else words(classes[path][key]) if key in classes[path] else ['undefined']  # as the present window has it
    return out


css = ''.join(open(os.path.join(built, 'assets', f)).read() for f in os.listdir(os.path.join(built, 'assets')) if f.endswith('.css'))
known = {re.sub(r'\\(.)', r'\1', c) for c in re.findall(r'\.((?:\\.|[\w-])+module__(?:\\.|[\w-])+)', css)}
RENAMED = {
    'src/features/theme/styles/Scroller.module.css': 'ThemeScroller',
    'src/features/user/components/modals/tabs/component_gallery_tab/shared.module.css': 'GalleryShared',
    'src/features/app/components/bottomsheets/shared.module.css': 'SheetShared',
}
out = [HEAD, '\n//! The class names of the present window, one module per `.module.css` file,\n//! spelled as in that file: `use css::MemberListItem as styles;`, `styles::buttonOffline`.\n',
       '\n#![allow(non_snake_case, non_upper_case_globals)]\n']
seen, unknown = set(), 0
for path in sorted(classes, key=lambda p: (os.path.basename(p).lower(), p)):
    base = os.path.basename(path)[:-len('.module.css')]
    module = RENAMED.get(path, base)
    assert module not in seen, f'two files are called {module}: add {path} to RENAMED'
    seen.add(module)
    out.append(f'\n/// `{path}`\npub mod {ident(module)} {{\n')
    done = {}
    for value in classes[path].values():
        names = words(value)
        local = names and re.match(re.escape(base) + r'\.module__(.+)___[\w-]{6}$', names[0])
        assert local, f'{path}: {value}'
        done[local[1]] = ' '.join(names)
    for local, value in sorted(done.items()):
        unknown += any(part not in known and part != 'undefined' for part in value.split(' '))
        out.append(f'    pub const {ident(local)}: &str = "{value}";\n')
    out.append('}\n')
out.append('\n/// Where pictures and sounds are served, named after their place under `src/media`.\npub mod files {\n')
for path, url in sorted(files.items()):
    name = re.sub(r'\W+', '_', re.sub(r'^src/(media/)?', '', path)).upper()
    out.append(f'    pub const {ident(name)}: &str = "{url}";\n')
out.append('}\n')
open(os.path.join(here, 'css/src/lib.rs'), 'w').write(''.join(out))
print(len(classes), 'style files,', sum(map(len, classes.values())), 'classes,', unknown, 'of them without a rule,', len(files), 'files')

# ---- icons ----
used = set()
source = sys.argv[4] if len(sys.argv) > 4 else None
for folder, _, names in os.walk(source or ''):
    for name in names:
        if name.endswith(('.ts', '.tsx')):
            text = open(os.path.join(folder, name)).read()
            for found in re.finditer(r"import\s+(?!type)\{([^}]*)\}\s+from '@phosphor-icons/react'", text):
                used |= {part.strip().split(' as ')[0] for part in found[1].split(',') if part.strip() and not part.strip().startswith('type ')}
used -= {'IconContext', 'IconBase'}
out = [HEAD, '\ncrate::icons! {\n']
paths = 0
for icon in sorted(used):
    text = open(os.path.join(phosphor, 'dist/defs', re.sub('Icon$', '', icon) + '.es.js')).read()
    weights = {}
    for found in re.finditer(r'\[\s*"(thin|light|regular|bold|fill|duotone)",(.*?)(?=\n  \],|\n  \]\n)', text, re.S):
        shapes = []
        for shape in re.finditer(r'createElement\(\s*"(\w+)",\s*\{(.*?)\}\s*\)', found[2], re.S):
            assert shape[1] == 'path', f'{icon}: <{shape[1]}>'
            shapes.append((re.search(r'd: "([^"]+)"', shape[2])[1], 'opacity: "0.2"' in shape[2]))
        weights[found[1]] = shapes
    assert len(weights) == 6 and all(weights.values()), icon
    paths += sum(map(len, weights.values()))
    drawn = ', '.join('[' + ', '.join(f'("{d}", {str(faint).lower()})' for d, faint in weights[w]) + ']' for w in ('thin', 'light', 'regular', 'bold', 'fill', 'duotone'))
    out.append(f'    {icon} [{drawn}]\n')
out.append('}\n')
open(os.path.join(here, 'icons/src/phosphor.rs'), 'w').write(''.join(out))
print(len(used), 'icons,', paths, 'paths')
