#!/usr/bin/env python3
"""How closely Relay's window follows the mouse while it is dragged about by its title bar (Windows only).

    python window-drag.py --client dist/window --relay before=<folder> --relay after=<folder>

Each folder holds a relay.exe. Fails when the last one comes along on fewer than half of the mouse's steps
(22 of 100 when every step waited for the screen, 99 without that; December 2026). A small plain window is dragged first, as the measure of what the machine can do.
The mouse is moved for real, so nobody should use the PC meanwhile.
"""
import argparse
import contextlib
import ctypes
import json
import math
import os
import pathlib
import subprocess
import sys
import tempfile
import time

import windows_hands as hands

SECONDS = 4
PLAIN = "import tkinter; w = tkinter.Tk(); w.title('Plain'); w.geometry('1000x650'); w.mainloop()"


def window_called(title, seconds=60):
    until = time.time() + seconds
    while time.time() < until:
        for window in hands.children():
            if hands.user.IsWindowVisible(hands.wintypes.HWND(window)) and hands.title_of(window) == title:
                return window
        time.sleep(0.2)
    raise RuntimeError(f"no window called {title}")


def drag(window):
    """Round and round, one turn a second; how often the window came along and how far behind it was."""
    hands.user.SetWindowPos(window, hands.wintypes.HWND(-1), 300, 200, 0, 0, 0x41)
    time.sleep(1)
    begin = hands.rect_of(window)
    x, y = begin.left + 300, begin.top + 14
    wide, high = hands.user.GetSystemMetrics(0), hands.user.GetSystemMetrics(1)

    def to(x, y):
        hands.send(hands.Input(0, hands.Either(mouse=hands.MouseInput(
            round(x * 65535 / (wide - 1)), round(y * 65535 / (high - 1)), 0, 0x8001, 0, 0))))

    hands.move(x, y)
    hands.button(True)
    places, behind, last, began = [], [], None, time.perf_counter()
    try:
        while (now := time.perf_counter() - began) < SECONDS:
            turn = now * 2 * math.pi
            across, down = 180 * math.sin(turn), 150 * (1 - math.cos(turn))
            to(x + across, y + down)
            time.sleep(0.002)
            rect = hands.rect_of(window)
            place = rect.left - begin.left, rect.top - begin.top
            if place != last:
                places.append(time.perf_counter())
                last = place
            behind.append(math.dist(place, (across, down)))
    finally:
        hands.button(False)
    gaps = sorted((b - a) * 1000 for a, b in zip(places, places[1:]))
    behind.sort()
    if not gaps:
        raise RuntimeError("the window did not move")
    return {"mouse_steps_a_second": round(len(behind) / SECONDS), "window_steps_a_second": round(len(places) / SECONDS),
            "ms_between_steps": {"middle": round(gaps[len(gaps) // 2], 1), "worst_of_20": round(gaps[len(gaps) * 19 // 20], 1), "longest": round(gaps[-1], 1)},
            "pixels_behind": {"middle": round(behind[len(behind) // 2]), "worst_of_20": round(behind[len(behind) * 19 // 20])}}


@contextlib.contextmanager
def running(command, **more):
    program = subprocess.Popen(command, **more)
    try:
        yield
    finally:
        program.kill()
        program.wait()
        time.sleep(1)


@contextlib.contextmanager
def contents_shown():
    """Windows' "Show window contents while dragging": on for people, off on a Windows server."""
    was = ctypes.c_int()
    hands.user.SystemParametersInfoW(0x26, 0, ctypes.byref(was), 0)
    hands.user.SystemParametersInfoW(0x25, 1, None, 0)
    try:
        yield
    finally:
        hands.user.SystemParametersInfoW(0x25, was.value, None, 0)


def drag_shown(title):
    """The window with this title, dragged as on a person's PC."""
    ctypes.WinDLL("winmm").timeBeginPeriod(1)
    hands.user.SetProcessDPIAware()
    with contents_shown():
        return drag(window_called(title))


def measure(options):
    found = {}
    with running([sys.executable, "-c", PLAIN]):
        found["plain window"] = drag(window_called("Plain"))
    for name, folder in (one.split("=", 1) for one in options.relay):
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
            env = {key: value for key, value in os.environ.items() if not key.upper().startswith("RELAY_")}
            for variable, part in (("PROFILE", "."), ("CONFIG", "config"), ("CRYPTO", "encryption"), ("SERVER_DATA", "server-data")):
                pathlib.Path(profile, part).mkdir(parents=True, exist_ok=True)
                env[f"RELAY_{variable}_DIR"] = str(pathlib.Path(profile, part))
            with running([str(pathlib.Path(folder, "relay.exe")), "--client", str(options.client.resolve())], env=env):
                window = window_called("Relay")
                time.sleep(15)  # The page is up and quiet.
                found[name] = [drag(window) for _ in range(2)]
    return found


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--client", required=True, type=pathlib.Path)
    parser.add_argument("--relay", required=True, action="append", help="name=folder")
    options = parser.parse_args()
    ctypes.WinDLL("winmm").timeBeginPeriod(1)
    ctypes.WinDLL("user32").SetProcessDPIAware()
    with contents_shown():
        found = measure(options)
    print(json.dumps(found, indent=1))
    best = max(run["window_steps_a_second"] / run["mouse_steps_a_second"] for run in list(found.values())[-1])
    if best < 0.5:
        sys.exit(f"FAILED: the window came along on {best:.0%} of the mouse's steps")


if __name__ == "__main__":
    main()
