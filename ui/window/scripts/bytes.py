#!/usr/bin/env python3
"""What the bytes of the program are: per section, per crate, and per function that is made for many types.

    scripts/build.sh app --release
    python3 scripts/bytes.py target/wasm32-unknown-unknown/release/app.wasm [<rows>]

Reads the file before wasm-bindgen and wasm-opt, which has the names. Needs `c++filt` (binutils) or `rustfilt`.
A function that code was put into counts for all of it, so "used by" is not in the numbers: build again to be sure.
"""
import collections, re, shutil, subprocess, sys

data = open(sys.argv[1], 'rb').read()
rows = int(sys.argv[2]) if len(sys.argv) > 2 else 40
SECTIONS = {1: 'types', 2: 'imports', 3: 'functions', 4: 'tables', 6: 'globals', 7: 'exports', 9: 'elements', 10: 'code', 11: 'data'}


def number(at):
    value = shift = 0
    while True:
        byte = data[at]
        at += 1
        value |= (byte & 127) << shift
        shift += 7
        if byte < 128:
            return value, at


def skip_import(at):
    """Over one import; also whether it is a function."""
    for _ in range(2):
        length, at = number(at)
        at += length
    kind, at = data[at], at + 1
    if kind == 0:
        return number(at)[1], True
    if kind == 3:
        return at + 2, False
    flags, at = number(at + 1 if kind == 1 else at)
    at = number(at)[1]
    return (number(at)[1] if flags & 1 else at), False


sizes, names, code, imported = collections.Counter(), {}, [], 0
at = 8
while at < len(data):
    kind, (length, start) = data[at], number(at + 1)
    end, title = start + length, SECTIONS.get(kind, str(kind))
    if kind == 0:
        long, here = number(start)
        title = data[here:here + long].decode()
        here += long
        while title == 'name' and here < end:
            part, (long, here) = data[here], number(here + 1)
            following = here + long
            if part == 1:
                count, here = number(here)
                for _ in range(count):
                    index, here = number(here)
                    long, here = number(here)
                    names[index] = data[here:here + long].decode('utf8', 'replace').replace('\n', ' ')
                    here += long
            here = following
        title += ' (not in the finished file)'
    elif kind == 2:
        count, here = number(start)
        for _ in range(count):
            here, is_function = skip_import(here)
            imported += is_function
    elif kind == 10:
        count, here = number(start)
        for index in range(count):
            long, here = number(here)
            code.append((index, long))
            here += long
    sizes[title] += length
    at = end

tool = next((tool for tool in (['rustfilt'], ['c++filt', '-s', 'rust']) if shutil.which(tool[0])), None)
if tool:
    read = subprocess.run(tool, input='\n'.join(names.values()), capture_output=True, text=True, check=True).stdout.split('\n')
    names = dict(zip(names, read))


def without_types(name):
    """`a::b::<c>` becomes `a::b::<>`; the type of `<T as Trait>::f` stays."""
    name = re.sub(r'::h[0-9a-f]{16}$|\[[0-9a-f]{8,16}\]', '', name).replace('->', '→')
    kept, depth = '', 0
    for letter in name:
        depth -= letter == '>'
        if depth == 0 or (depth == 1 and kept.startswith('<') and kept.count('<') == 1 and letter not in '<>'):
            kept += letter
        depth += letter == '<'
    return kept


crates, functions, copies = collections.Counter(), collections.Counter(), collections.Counter()
for index, size in code:
    name = names.get(index + imported, '?')
    first = re.search(r'[A-Za-z_]\w*(?=(\[[0-9a-f]+\])?::)', name)
    crates[first.group(0) if first else name[:30]] += size
    functions[without_types(name)] += size
    copies[without_types(name)] += 1

for title, size in sizes.most_common(6):
    print(f'{size / 1e6:8.2f} MB  {title}')
print(f'\n{len(code)} functions. By crate:')
for name, size in crates.most_common(rows):
    print(f'{size / 1e3:9.0f} kB  {name}')
print('\nThe same function, made for many types:')
for name, size in functions.most_common(rows):
    print(f'{size / 1e3:9.0f} kB {copies[name]:6}  {name[:150]}')
