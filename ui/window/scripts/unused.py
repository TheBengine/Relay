#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Public things no other line names: the compiler says nothing about those, because another crate could use them.

    python3 scripts/unused.py            names that stand nowhere but where they are made
    python3 scripts/unused.py --tests    also those that only tests name
    python3 scripts/unused.py --slots    slots that nobody fills, and slots that nobody asks

Goes by names alone: two things of the same name hide each other. Taking one away can make the next one unused, so run it again.
"""
import collections, pathlib, re, sys

HERE = pathlib.Path(__file__).resolve().parent.parent
MADE = {'css', 'icons', 'markdown_ast', 'markdown_parser'}  # made from the source, or not ours
WORD = re.compile(r'[A-Za-z_][A-Za-z0-9_]*')
ITEM = re.compile(r'^\s*pub(?:\([^)]*\))? (?:const fn|async fn|unsafe fn|fn|struct|enum|const|static|type|trait) ([A-Za-z_][A-Za-z0-9_]*)', re.M)


def without_words(text):
    """No comments and no `pub use`: naming something there is not using it."""
    text = re.sub(r'//[^\n]*', '', text)
    return re.sub(r'^\s*pub(?:\([^)]*\))? use [^;]*;', '', text, flags=re.M)


def split_tests(path, text):
    if 'tests' in str(path.relative_to(HERE)):
        return '', text
    at = text.find('#[cfg(test)]\nmod ')
    return (text, '') if at < 0 else (text[:at], text[at:])


def main():
    files = [f for top in HERE.iterdir() if top.is_dir() and top.name not in ('target', 'dist', 'libraries') for f in top.rglob('*.rs') if '/target/' not in str(f)]
    used, in_tests, read = collections.Counter(), collections.Counter(), {}
    for file in files:
        code, tests = split_tests(file, without_words(file.read_text()))
        read[file] = code
        used.update(WORD.findall(code))
        in_tests.update(WORD.findall(tests))
    if '--slots' in sys.argv:
        everything = '\n'.join(read.values())
        for file in files:
            if '/state/src/slots/' not in str(file):
                continue
            for name in re.findall(r'^    pub ([A-Z][A-Z0-9_]+)\(', read[file], re.M):
                filled = re.search(rf'\b{name}\s*\.\s*(?:fill|add|put|set)\b', everything)
                asked = re.search(rf'\b{name}\s*\.\s*(?:call|is_filled|get|all|try_call|iter|with)\b', everything) or used[name] > (2 if filled else 1) + len(re.findall(rf'^use [^;]*\b{name}\b', everything, re.M))
                if not (filled and asked):
                    print(f"{file.relative_to(HERE)}: {name} {'is never filled' if not filled else 'is never asked'}")
        return
    for file in sorted(files):
        crate = file.relative_to(HERE).parts[1] if file.relative_to(HERE).parts[0] == 'crates' else ''
        if not crate or crate in MADE or 'generated' in str(file) or crate.endswith('tests') or crate in ('editor-page', 'gallery'):
            continue
        for found in ITEM.finditer(read[file]):
            name = found[1]
            if used[name] > 1 or (in_tests[name] and '--tests' not in sys.argv):
                continue
            line = read[file][:found.start(1)].count('\n') + 1
            print(f'{file.relative_to(HERE)}: {name}{" (only tests)" if in_tests[name] else ""}')


main()
