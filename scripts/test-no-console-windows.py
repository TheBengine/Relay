#!/usr/bin/env python3
"""Windows runtime check: starting Relay must not show any console window.

Watches every top-level window on the desktop while it

1. proves it can see a console: starts ``cmd.exe`` in a new console, which
   must be caught;
2. proves the scheduled-task wrapper is silent: ``conhost.exe --headless
   powershell.exe ...`` must show nothing;
3. starts the release client (``dist\\relay.exe``) with an isolated profile
   and lets it run, so it starts its helpers, then closes it.

Any console window (classic conhost or Windows Terminal) that appears during
steps 2 and 3 fails the test, including a flash of a few milliseconds.
"""
from __future__ import annotations

import argparse
import ctypes
import ctypes.wintypes as wt
import os
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

if sys.platform != "win32":
    raise SystemExit("Windows only.")

user32 = ctypes.WinDLL("user32", use_last_error=True)
CONSOLE_CLASSES = {"ConsoleWindowClass", "CASCADIA_HOSTING_WINDOW_CLASS", "PseudoConsoleWindow"}
EnumProc = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)


def visible_consoles() -> dict[int, str]:
    found: dict[int, str] = {}

    def visit(hwnd, _):
        if user32.IsWindowVisible(hwnd):
            name = ctypes.create_unicode_buffer(256)
            user32.GetClassNameW(hwnd, name, 256)
            if name.value in CONSOLE_CLASSES:
                title = ctypes.create_unicode_buffer(512)
                user32.GetWindowTextW(hwnd, title, 512)
                found[int(hwnd)] = f"{name.value} '{title.value}'"
        return True

    user32.EnumWindows(EnumProc(visit), 0)
    return found


class Watch:
    """Polls every 5 ms and records console windows that were not there before."""

    def __init__(self) -> None:
        self.before = visible_consoles()
        self.seen: dict[int, str] = {}
        self._stop = threading.Event()
        self._thread = threading.Thread(target=self._run, daemon=True)

    def _run(self) -> None:
        while not self._stop.is_set():
            for hwnd, label in visible_consoles().items():
                if hwnd not in self.before:
                    self.seen.setdefault(hwnd, label)
            time.sleep(0.005)

    def __enter__(self) -> "Watch":
        self._thread.start()
        return self

    def __exit__(self, *_) -> None:
        time.sleep(0.3)
        self._stop.set()
        self._thread.join()


def kill_tree(pid: int) -> None:
    subprocess.run(["taskkill", "/PID", str(pid), "/T", "/F"], capture_output=True,
                   creationflags=subprocess.CREATE_NO_WINDOW)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--client", type=Path, default=Path("dist/relay.exe"))
    parser.add_argument("--seconds", type=float, default=20)
    arguments = parser.parse_args()
    failures = 0

    with Watch() as watch:
        probe = subprocess.Popen(["cmd.exe", "/c", "ping -n 2 127.0.0.1 >nul"],
                                 creationflags=subprocess.CREATE_NEW_CONSOLE)
        probe.wait(timeout=30)
    if watch.seen:
        print("PASS watcher sees a console window:", *watch.seen.values())
    else:
        print("FAIL watcher did not see a deliberate console window; results would mean nothing")
        return 2

    with Watch() as watch:
        quiet = subprocess.Popen(["conhost.exe", "--headless", "powershell.exe", "-NoProfile",
                                  "-NonInteractive", "-Command", "Start-Sleep -Milliseconds 1500"],
                                 creationflags=subprocess.CREATE_NEW_CONSOLE)
        quiet.wait(timeout=30)
    if watch.seen:
        failures += 1
        print("FAIL conhost --headless showed:", *watch.seen.values())
    else:
        print("PASS conhost --headless powershell shows no window")

    if not arguments.client.exists():
        print(f"SKIP client: {arguments.client} not found")
        return 1 if failures else 0
    with tempfile.TemporaryDirectory(prefix="relay-no-console-") as profile:
        environment = dict(os.environ, RELAY_PROFILE_DIR=profile)
        with Watch() as watch:
            client = subprocess.Popen([str(arguments.client.resolve())], env=environment,
                                      cwd=arguments.client.resolve().parent.parent)
            time.sleep(arguments.seconds)
            alive = client.poll() is None
            kill_tree(client.pid)
        if watch.seen:
            failures += 1
            print("FAIL the client showed a console window:", *watch.seen.values())
        else:
            state = "ran" if alive else f"exited with {client.returncode}"
            print(f"PASS the client {state} for {arguments.seconds:g} s without any console window")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
