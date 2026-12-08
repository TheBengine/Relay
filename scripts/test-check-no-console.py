#!/usr/bin/env python3
"""Self-test for check-no-console.py: each known way to open a console fails."""
from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path

CHECK = Path(__file__).resolve().parent / "check-no-console.py"

MAIN_RS = '#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]\nfn main() {}\n'


def tree(files: dict[str, str]) -> Path:
    root = Path(tempfile.mkdtemp(prefix="no-console-"))
    for name, text in {"crates/relay-client/src/main.rs": MAIN_RS, **files}.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
    return root


def run(root: Path) -> subprocess.CompletedProcess:
    return subprocess.run([sys.executable, "-I", str(CHECK), "--root", str(root)],
                          capture_output=True, text=True, timeout=60)


def expect(name: str, files: dict[str, str], ok: bool, needle: str = "") -> None:
    result = run(tree(files))
    passed = (result.returncode == 0) == ok and needle in result.stderr
    print(("PASS " if passed else "FAIL ") + name)
    if not passed:
        print(result.stdout, result.stderr)
        raise SystemExit(1)


def main() -> None:
    expect("clean tree", {}, True)
    expect("console client", {"crates/relay-client/src/main.rs": "fn main() {}\n"}, False, "windows_subsystem")
    expect("visible child", {"crates/relay-client/src/a.rs":
        'fn f() { std::process::Command::new("x.exe").spawn().unwrap(); }\n'}, False, "a.rs:1")
    expect("hidden child", {"crates/relay-client/src/a.rs":
        'fn f() {\n let mut c = std::process::Command::new("x.exe");\n'
        ' #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }\n'
        ' c.spawn().unwrap();\n}\n'}, True)
    expect("helper hides child", {"crates/relay-client/src/a.rs":
        'fn f() { let mut c = Command::new("x"); hidden(&mut c); c.spawn(); }\n'}, True)
    expect("test-only child", {"crates/relay-client/src/a.rs":
        '#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() { Command::new("cmd.exe").spawn(); }\n}\n'}, True)
    expect("explained exception", {"crates/relay-client/src/a.rs":
        '// no-console: opens a GUI program\nfn f() { Command::new("notepad.exe").spawn(); }\n'}, True)
    expect("visible Start-Process", {"scripts/launch-stack.ps1":
        "Start-Process -FilePath $x -PassThru\n"}, False, "Start-Process")
    expect("hidden Start-Process", {"scripts/launch-stack.ps1":
        "Start-Process -FilePath $x -WindowStyle Hidden -PassThru\n"}, True)
    expect("ProcessStartInfo with window", {"scripts/launch-stack.ps1":
        "$s=[Diagnostics.ProcessStartInfo]::new()\n$s.UseShellExecute=$false\n"}, False, "CreateNoWindow")
    expect("installer runs console program", {"deploy/windows/Relay.iss":
        '[Run]\nFilename: "{app}\\relay-server.exe"; Parameters: "--x"; Flags: waituntilterminated\n'},
        False, "runhidden")
    expect("installer opens app", {"deploy/windows/Relay.iss":
        '[Run]\nFilename: "{app}\\relay.exe"; Flags: nowait postinstall skipifsilent\n'}, True)
    expect("installer Exec shown", {"deploy/windows/Relay.iss":
        "[Code]\nbegin\n  Exec(PowerShell, Params, '', SW_SHOWNORMAL, ewWaitUntilTerminated, Code);\nend;\n"},
        False, "SW_HIDE")
    expect("installer Exec hidden", {"deploy/windows/Relay.iss":
        "[Code]\nbegin\n  Exec(PowerShell, Params, '',\n    SW_HIDE, ewWaitUntilTerminated, Code);\nend;\n"}, True)
    expect("scheduled PowerShell", {"scripts/register-x.ps1":
        "$a = New-ScheduledTaskAction -Execute 'powershell.exe' `\n    -Argument \"-WindowStyle Hidden -File x\"\n"},
        False, "scheduled task")
    expect("scheduled headless PowerShell", {"scripts/register-x.ps1":
        "$a = New-ScheduledTaskAction -Execute 'conhost.exe' `\n    -Argument \"--headless powershell.exe -File x\"\n"},
        True)
    expect("launcher without CreateNoWindow", {"launcher/RelayLauncher.cs":
        "var s = new ProcessStartInfo\n{\n    UseShellExecute = false\n};\n"}, False, "CreateNoWindow")
    expect("Go helper visible child", {"network-helper/main.go":
        'package main\nfunc f() { exec.Command("x").Run() }\n'}, False, "exec.Command")


if __name__ == "__main__":
    main()
