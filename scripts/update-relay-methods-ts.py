#!/usr/bin/env python3
"""Rewrites ui/fluxer/relay/host/methods.ts from the Rust method catalogue.

Run after changing crates/relay-fluxer-bridge/src/relay_host/methods.rs. The
Rust test `typescript_mirror_lists_the_same_methods` fails until you do.
"""
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parent.parent
SOURCE = ROOT / "crates/relay-fluxer-bridge/src/relay_host/methods.rs"
TARGET = ROOT / "ui/fluxer/relay/host/methods.ts"

text = SOURCE.read_text(encoding="utf-8")
methods = re.findall(r'(?:read|write|action)\("([a-z0-9_.]+)"', text)
topics_block = text[text.index("pub const TOPICS"):text.index("];", text.index("pub const TOPICS"))]
topics = re.findall(r'^\s*\("([a-z0-9_.]+)", "', topics_block, re.M)
panels_block = text[text.index("pub const PANELS"):text.index("];", text.index("pub const PANELS"))]
panels = re.findall(r'^\s*\("([a-z0-9_]+)", "', panels_block, re.M)
lines = [
    "// SPDX-License-Identifier: AGPL-3.0-or-later",
    "//",
    "// Method and topic names of the Relay-only channel. Generated from",
    "// crates/relay-fluxer-bridge/src/relay_host/methods.rs by",
    "// scripts/update-relay-methods-ts.py; the Rust test",
    "// `typescript_mirror_lists_the_same_methods` fails when the two differ.",
    "// Other streams own call.*, devices.* (voice), clips.*, files.* (messaging) and people.* (friends and DMs).",
    "",
    "export const RELAY_METHODS = [",
    *[f"\t'{m}'," for m in methods],
    "] as const;",
    "",
    "export const RELAY_TOPICS = [",
    *[f"\t'{t}'," for t in topics],
    "] as const;",
    "",
    "type OtherStreamMethod = `call.${string}` | `devices.${string}` | `clips.${string}` | `files.${string}` | `messaging.${string}` | `people.${string}`;",
    "",
    "export type RelayMethod = (typeof RELAY_METHODS)[number] | OtherStreamMethod;",
    "export type RelayTopic = (typeof RELAY_TOPICS)[number] | 'call' | 'devices' | 'people' | 'files' | 'messaging.sendWait' | 'messaging.protection';",
    "",
    "export const RELAY_PANELS = [",
    *[f"\t'{p}'," for p in panels],
    "] as const;",
    "",
    "export type RelayPanel = (typeof RELAY_PANELS)[number];",
    "",
]
TARGET.write_text("\n".join(lines), encoding="utf-8", newline="\n")
print(f"{len(methods)} methods, {len(topics)} topics, {len(panels)} panels")
