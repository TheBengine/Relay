#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Functions that are written but not in the built program: the linker leaves out what nothing calls.

    scripts/window.sh && python3 scripts/unused_built.py

Reads the names in target/wasm32-unknown-unknown/debug/app.wasm, so it sees through crates, unlike the compiler, and tells
two things of the same name apart, unlike unused.py. `ALL` before a file: nothing of it is there. Look before you delete:
what is not called may also be something that was forgotten, and a few lines are only for tests or for native builds.
"""
import collections, pathlib, re, sys

HERE = pathlib.Path(__file__).resolve().parent.parent
MADE = {'css', 'icons', 'gallery', 'ui-base-tests', 'editor-page', 'view-macro', 'markdown_parser', 'markdown_ast'}
WORD = re.compile(r'[A-Za-z_]\w*')
FN = re.compile(r'^[ \t]*(?:pub(?:\([^)]*\))? )?(?:async )?fn (\w+)', re.M)


def words(name):
    """The identifiers of a mangled name, each with its length before it; `x x` when x stands there twice."""
    found, at = set(), 0
    while at < len(name):
        if not name[at].isdigit():
            at += 1
            continue
        digits = re.compile(r'\d{1,3}').match(name, at)[0]
        for size in range(len(digits), 0, -1):
            start = at + size + (name[at + size:at + size + 1] == '_')
            length = int(digits[:size])
            word = name[start:start + length]
            if length and len(word) == length and WORD.fullmatch(word):
                found.add(f'{word} {word}' if word in found else word)
                at = start + length
                break
        else:
            at += 1
    return found


def written():
    for file in sorted((HERE / 'crates').glob('*/src/**/*.rs')):
        crate = file.relative_to(HERE).parts[1]
        if crate in MADE or 'generated' in str(file) or 'tests' in file.name:
            continue
        module = {'mod': file.parent.name, 'lib': crate.replace('-', '_')}.get(file.stem, file.stem)
        yield file, crate.replace('-', '_'), module, FN.findall(re.split(r'#\[cfg\(test\)\]\s*mod ', file.read_text())[0])


def main():
    program = (HERE / 'target/wasm32-unknown-unknown/debug/app.wasm').read_bytes()
    names = set(re.findall(r'_R[A-Za-z0-9_.$]{8,}', program[program.rfind(b'\x04name'):].decode('latin1')))
    files = list(written())
    crates, modules = {crate for _, crate, _, _ in files}, {module for _, _, module, _ in files}
    functions = {name for *_, names_ in files for name in names_}
    there = collections.defaultdict(set)
    for name in names:
        # The number of a crate can hold digits that look like a length.
        plain = re.sub(r'Cs[0-9A-Za-z]+_(?=\d)', 'C', name)
        found = words(name) | words(plain) | words(re.sub(r's[0-9A-Za-z]?_(?=\d)', '_', plain))
        inside, called = found & crates, found & functions
        for module in found & modules:
            for function in called:
                there[module, function] |= inside
            if f'{module} {module}' in found:
                there[module, module + '()'] |= inside
    for file, crate, module, functions in files:
        missing = [name for name in functions if crate not in there.get((module, name if name != module else name + '()'), ())]
        if missing:
            print('ALL' if len(missing) == len(functions) else '   ', file.relative_to(HERE), *missing)


main()
