#!/usr/bin/env python3
"""Settles merge conflicts whose two sides only list modules or uses: both sides are kept, sorted, once each."""
import re, subprocess, sys

def git(*a):
    return subprocess.run(["git", *a], capture_output=True, text=True, check=True).stdout.split("\n")

BLOCK = re.compile(r"<<<<<<< [^\n]*\n(.*?)=======\n(.*?)>>>>>>> [^\n]*\n", re.S)
LINE = re.compile(r"^(pub(\(crate\))? )?(mod|use) [\w:{}, *]+;$")
left = 0
for path in filter(None, git("diff", "--name-only", "--diff-filter=U", "--relative")):
    try:
        text = open(path).read()
    except (FileNotFoundError, UnicodeDecodeError):
        left += 1
        continue

    def both(m):
        lines = (m[1] + m[2]).splitlines()
        return "\n".join(sorted(set(lines))) + "\n" if all(LINE.match(l) for l in lines) else m[0]

    new = BLOCK.sub(both, text)
    if "<<<<<<< " in new or new == text:
        left += 1
        continue
    open(path, "w").write(new)
    git("add", "--", path)
sys.exit(1 if left else 0)
