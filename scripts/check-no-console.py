#!/usr/bin/env python3
"""Guard against Relay opening a console (terminal) window on Windows.

Relay is a desktop app: nothing it starts on a member's PC may flash or leave
a black terminal window. This check runs on any OS (CI runs it on Linux) and
fails when a change could bring a console window back:

* the release client must keep ``windows_subsystem = "windows"``;
* every ``Command::new`` in shipped Rust code must set ``CREATE_NO_WINDOW``
  (``creation_flags``) or go through a helper listed in ``HIDING_HELPERS``;
* PowerShell scripts that Relay or its installer run must start children
  hidden (``Start-Process -WindowStyle Hidden``/``-NoNewWindow``, or a
  ``ProcessStartInfo`` with ``CreateNoWindow``);
* the Inno Setup installer may run console programs only hidden
  (``runhidden`` / ``SW_HIDE``);
* the C# launcher must start the client with ``CreateNoWindow``;
* the Go helper must hide any child process it starts;
* a Windows scheduled task must not start a console program directly
  (PowerShell's ``-WindowStyle Hidden`` still flashes a window): wrap it in
  ``conhost.exe --headless`` or use a windowless program such as pythonw.exe.

A deliberate exception needs ``no-console: <reason>`` in a comment on the
line or within the three lines above it.

With ``--binary PATH`` (Windows build output) it also checks that each named
executable is a GUI-subsystem PE file.
"""
from __future__ import annotations

import argparse
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# Functions that apply CREATE_NO_WINDOW to a Command they receive.
HIDING_HELPERS = {
    # handover_runtime.rs: fn hidden(command: &mut Command)
    "hidden(",
    # replica_copy.rs: fn supervise(mut command: Command, ...) sets the flag
    # before spawning.
    "supervise(",
}

# Executables Relay's installer starts on purpose with a visible window. They
# are GUI-subsystem programs, so Windows never gives them a console.
GUI_PROGRAMS = ("relay.exe", "{#RelayClientExecutable}")

# Scripts that ship in the package and that Relay, its installer or its stack
# supervisor run unattended.
SHIPPED_SCRIPTS = (
    "scripts/launch-stack.ps1",
    "scripts/supervise-stack.ps1",
    "scripts/probe-host-network.ps1",
    "scripts/hosting-paths.ps1",
    "scripts/shell-runtime.ps1",
    "scripts/stop-server.ps1",
    "scripts/public-host-config.ps1",
    "scripts/launch-server.ps1",
    "scripts/launch-app.ps1",
    "deploy/windows/StopLocalServer.ps1",
)

EXCEPTION = re.compile(r"no-console:\s*\S")


class Report:
    def __init__(self) -> None:
        self.problems: list[str] = []

    def fail(self, path: Path, line: int, message: str) -> None:
        self.problems.append(f"{path.relative_to(ROOT).as_posix()}:{line}: {message}")


def excepted(lines: list[str], index: int) -> bool:
    return any(EXCEPTION.search(lines[i]) for i in range(max(0, index - 3), index + 1))


def strip_rust_comment(line: str) -> str:
    position = line.find("//")
    return line if position < 0 else line[:position]


def rust_test_lines(lines: list[str]) -> set[int]:
    """Line indexes inside `#[cfg(test)]` (or windows+test) modules/functions."""
    inside: set[int] = set()
    index = 0
    while index < len(lines):
        attribute = lines[index].strip()
        if re.match(r"#\[cfg\((all\()?.*\btest\b", attribute) and "not(test)" not in attribute:
            # Skip further attributes, then take the item's braces.
            start = index
            index += 1
            while index < len(lines) and lines[index].strip().startswith("#["):
                index += 1
            depth = 0
            opened = False
            while index < len(lines):
                code = strip_rust_comment(lines[index])
                depth += code.count("{") - code.count("}")
                if "{" in code:
                    opened = True
                inside.add(index)
                if opened and depth <= 0:
                    break
                if not opened and code.rstrip().endswith(";"):
                    break
                index += 1
            inside.update(range(start, index + 1))
        index += 1
    return inside


def check_rust(report: Report) -> int:
    sites = 0
    files = [
        *ROOT.glob("crates/*/src/**/*.rs"),
        *ROOT.glob("iroh-helper/src/**/*.rs"),
    ]
    for path in sorted(files):
        name = path.name
        if name == "tests.rs" or name.endswith("_tests.rs") or "fixtures" in path.parts:
            continue
        text = path.read_text(encoding="utf-8")
        if "Command::new" not in text:
            continue
        lines = text.splitlines()
        tests = rust_test_lines(lines)
        for index, line in enumerate(lines):
            code = strip_rust_comment(line)
            if not re.search(r"\bCommand::new\s*\(", code) or "CreateCommand::new" in code:
                continue
            if index in tests or excepted(lines, index):
                continue
            sites += 1
            # The builder chain, or the statements that finish configuring the
            # same command, normally follow within a few dozen lines.
            window = "\n".join(strip_rust_comment(l) for l in lines[index:index + 45])
            if "creation_flags(" in window or any(h in window for h in HIDING_HELPERS):
                continue
            report.fail(
                path,
                index + 1,
                "Command::new without creation_flags(CREATE_NO_WINDOW); on Windows a "
                "console child would open a terminal window",
            )
    return sites


def check_client_subsystem(report: Report) -> None:
    path = ROOT / "crates/relay-client/src/main.rs"
    head = path.read_text(encoding="utf-8")[:600]
    if 'windows_subsystem = "windows"' not in head:
        report.fail(path, 1, 'the client must keep #![windows_subsystem = "windows"] for release builds')


def check_powershell(report: Report) -> None:
    for relative in SHIPPED_SCRIPTS:
        path = ROOT / relative
        if not path.exists():
            continue
        lines = path.read_text(encoding="utf-8-sig").splitlines()
        for index, line in enumerate(lines):
            code = line.split("#", 1)[0] if not line.lstrip().startswith("<#") else ""
            lowered = code.lower()
            if "start-process" in lowered and not excepted(lines, index):
                if not re.search(r"-windowstyle\s+['\"]?hidden|-nonewwindow", lowered):
                    report.fail(path, index + 1, "Start-Process without -WindowStyle Hidden or -NoNewWindow")
            if re.search(r"\bstart\s+(cmd|powershell|pwsh)", lowered) and not excepted(lines, index):
                report.fail(path, index + 1, "'start' opens a new console window")
        text = "\n".join(lines)
        for match in re.finditer(r"ProcessStartInfo\]::new\(\)|New-Object\s+(System\.)?Diagnostics\.ProcessStartInfo", text, re.I):
            line = text.count("\n", 0, match.start())
            following = "\n".join(lines[line:line + 15])
            if "CreateNoWindow=$true" not in following.replace(" ", "") and not excepted(lines, line):
                report.fail(path, line + 1, "ProcessStartInfo without CreateNoWindow=$true")


def check_inno(report: Report) -> None:
    for path in sorted((ROOT / "deploy/windows").glob("*.iss")):
        lines = path.read_text(encoding="utf-8-sig").splitlines()
        section = ""
        for index, line in enumerate(lines):
            stripped = line.strip()
            if stripped.startswith(";"):
                continue
            header = re.match(r"\[(\w+)\]", stripped)
            if header:
                section = header.group(1).lower()
                continue
            if section in ("run", "uninstallrun") and stripped.lower().startswith("filename:"):
                program = re.search(r'Filename:\s*"([^"]+)"', stripped, re.I)
                target = program.group(1) if program else ""
                flags = re.search(r"Flags:\s*([^;]+)", stripped, re.I)
                flag_set = set(flags.group(1).lower().split()) if flags else set()
                gui = target.lower().endswith(tuple(p.lower() for p in GUI_PROGRAMS))
                if not ("runhidden" in flag_set or (gui and "postinstall" in flag_set)) and not excepted(lines, index):
                    report.fail(path, index + 1, f"[{section}] entry for {target} needs Flags: runhidden")
            if section == "code":
                call = re.search(r"\b(Exec|ExecAsOriginalUser|ShellExec)\s*\(", stripped)
                if not call:
                    continue
                statement = " ".join(l.strip() for l in lines[index:index + 6])
                statement = statement.split(";", 1)[0] if call.group(1) == "ShellExec" else statement
                if "SW_HIDE" in statement:
                    continue
                if any(p.lower() in statement.lower() for p in GUI_PROGRAMS) and "SW_SHOW" in statement:
                    continue
                if excepted(lines, index):
                    continue
                report.fail(path, index + 1, f"{call.group(1)} without SW_HIDE")


def check_launcher(report: Report) -> None:
    path = ROOT / "launcher/RelayLauncher.cs"
    if not path.exists():
        return
    lines = path.read_text(encoding="utf-8").splitlines()
    for index, line in enumerate(lines):
        if "new ProcessStartInfo" in line:
            block = "\n".join(lines[index:index + 12])
            if "CreateNoWindow = true" not in block and not excepted(lines, index):
                report.fail(path, index + 1, "ProcessStartInfo without CreateNoWindow = true")


def check_go(report: Report) -> None:
    for path in sorted((ROOT / "network-helper").glob("*.go")):
        if path.name.endswith("_test.go"):
            continue
        lines = path.read_text(encoding="utf-8").splitlines()
        for index, line in enumerate(lines):
            if re.search(r"\bexec\.Command(Context)?\(", line.split("//", 1)[0]):
                window = "\n".join(lines[index:index + 20])
                if "HideWindow" not in window and "CREATE_NO_WINDOW" not in window and not excepted(lines, index):
                    report.fail(path, index + 1, "exec.Command without SysProcAttr HideWindow/CREATE_NO_WINDOW")


CONSOLE_PROGRAMS = ("powershell", "pwsh", "python.exe", "cmd", "py.exe", "git")


def check_scheduled_tasks(report: Report) -> None:
    for path in sorted(ROOT.glob("scripts/*.ps1")) + sorted((ROOT / "deploy/windows").glob("*.ps1")):
        lines = path.read_text(encoding="utf-8-sig").splitlines()
        for index, line in enumerate(lines):
            if "New-ScheduledTaskAction" not in line or excepted(lines, index):
                continue
            # The action can continue over backtick-continued lines.
            statement = line
            follow = index
            while statement.rstrip().endswith("`") and follow + 1 < len(lines):
                follow += 1
                statement = statement.rstrip()[:-1] + " " + lines[follow]
            execute = re.search(r"-Execute\s+(['\"]?)([^'\"\s]+)\1", statement, re.I)
            program = execute.group(2).lower() if execute else ""
            if "conhost" in program and "--headless" in statement:
                continue
            if program.endswith(CONSOLE_PROGRAMS) or program.endswith(tuple(p + ".exe" for p in CONSOLE_PROGRAMS)) or program.startswith("$"):
                report.fail(path, index + 1, "scheduled task starts a console program; use "
                            "-Execute 'conhost.exe' -Argument '--headless <program> ...'")


def pe_subsystem(path: Path) -> int:
    image = path.read_bytes()
    pe = struct.unpack_from("<I", image, 0x3C)[0]
    if image[pe:pe + 4] != b"PE\0\0":
        raise ValueError("not a PE file")
    return struct.unpack_from("<H", image, pe + 24 + 68)[0]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n", 1)[0])
    parser.add_argument("--root", type=Path, help="repository to check (default: this one)")
    parser.add_argument("--binary", action="append", default=[], type=Path,
                        help="built executable that must be GUI subsystem (repeatable)")
    arguments = parser.parse_args()
    if arguments.root:
        global ROOT
        ROOT = arguments.root.resolve()
    report = Report()
    check_client_subsystem(report)
    sites = check_rust(report)
    check_powershell(report)
    check_inno(report)
    check_launcher(report)
    check_go(report)
    check_scheduled_tasks(report)
    for binary in arguments.binary:
        subsystem = pe_subsystem(binary)
        if subsystem != 2:
            report.problems.append(f"{binary}: subsystem {subsystem}, expected 2 (Windows GUI)")
    if report.problems:
        print("Relay could open a console window on Windows:", file=sys.stderr)
        for problem in report.problems:
            print(f"  {problem}", file=sys.stderr)
        return 1
    print(f"No console windows: {sites} process launches checked, all hidden.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
