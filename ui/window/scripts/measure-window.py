#!/usr/bin/env python3
"""How quick a window is in the real Relay: channels, start, typing and memory.

    python3 scripts/measure-window.py --programs <folder> --client <window> --out numbers.json --name "2.1.1, Rust window"
    python3 scripts/measure-window.py --table numbers/*.json

The programs are those of try-window.py: relay.exe with its WebView2 on Windows, relay-web with a headless
Chromium on Linux. Channels are timed in the page from the click until their messages are drawn:
"first time" is the first visit after a start, so the messages have to come from the server, and
"again" a later one. A start is timed from starting the program (on Linux: the browser) with an
account that is signed in, until messages and text field stand there and the kept picture is gone.
"""
import argparse
import contextlib
import importlib.util
import json
import os
import pathlib
import re
import shutil
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("try_window", HERE / "try-window.py")
trying = importlib.util.module_from_spec(spec)
spec.loader.exec_module(trying)
ui, WINDOWS = trying.ui, trying.WINDOWS

ROOMS = ["planning", "drawings", "budget", "reports", "holiday", "music"]
# The messages of the wanted channel are in the page, one frame has begun and its drawing is over.
SWITCH = """(name => new Promise(done => {
  const row = [...document.querySelectorAll('[data-flx="app.generic-channel-item.focus-target"]')]
    .find(node => (node.getAttribute('aria-label') || '').startsWith(name));
  if (!row) return done(null);
  const box = row.getBoundingClientRect(), begin = performance.now();
  const at = {bubbles: true, cancelable: true, button: 0, clientX: box.x + box.width / 2, clientY: box.y + box.height / 2};
  const hit = document.elementFromPoint(at.clientX, at.clientY) || row;
  for (const kind of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click'])
    hit.dispatchEvent(new (kind[0] === 'p' ? PointerEvent : MouseEvent)(kind, at));
  const look = () => {
  if (at.frames.length < 60) at.frames.push(Math.round(performance.now()));
    if (document.querySelector(`[role=list][aria-label="Messages in ${name}"] [role=article]`)) requestAnimationFrame(() => {
      const after = new MessageChannel(); after.port1.onmessage = () => done(performance.now() - begin); after.port2.postMessage(0);
    });
    else if (performance.now() - begin < 8000) setTimeout(look, 0); else done(null);
  };
  look();
}))"""
READY = """(!document.getElementById('fluxer-boot-frame') && document.querySelector('#root [contenteditable=true]')
  && document.querySelector('#root [role=article]')) ? 1 : 0"""
# In milliseconds since 1970, to be held against the clock of this script.
USABLE = f"""new Promise(done => {{ const look = () => {{
  if ({READY}) done(performance.timeOrigin + performance.now()); else requestAnimationFrame(look); }}; look(); }})"""
PAINTED = """(() => { const paint = performance.getEntriesByName('first-contentful-paint')[0];
  return paint ? performance.timeOrigin + paint.startTime : null; })()"""


def stop(message):
    sys.exit("FAILED: " + message)


def processor_time(page):
    return next(m["value"] for m in page.call("Performance.getMetrics")["metrics"] if m["name"] == "TaskDuration") * 1000


def page_memory():
    """Private memory in MB of the largest process that shows a page."""
    if WINDOWS:
        found = subprocess.run(["powershell", "-NoProfile", "-Command",
                                "Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | "
                                "Where-Object CommandLine -match 'type=renderer' | ForEach-Object PrivatePageCount"],
                               capture_output=True, text=True, check=True).stdout.split()
        return max(map(int, found), default=0) / 1e6
    largest = 0
    for folder in pathlib.Path("/proc").glob("[0-9]*"):
        with contextlib.suppress(OSError, AttributeError):
            if b"--type=renderer" in (folder / "cmdline").read_bytes():
                rollup = (folder / "smaps_rollup").read_text()
                largest = max(largest, int(re.search(r"Private_Dirty:\s+(\d+)", rollup)[1]))
    return largest / 1e3


# Written into a copy of the window: the browser's own "first words or pictures" passes over the grey card, which has neither.
MARKS = """<script nonce="{{CSP_NONCE_PLACEHOLDER}}">(() => { const at = window.__startMarks = {frames: []}; let asked = false;
const drawn = name => { const after = new MessageChannel(); after.port1.onmessage = () => { at[name] = performance.now(); }; after.port2.postMessage(0); };
const look = () => {
  if (at.frames.length < 60) at.frames.push(Math.round(performance.now()));
  if (!at.card && document.querySelector('#root')?.firstElementChild) { at.card = 1; drawn('card'); }
  if (!asked && window.__relayProgram) { asked = true;
    window.__relayProgram.then(() => { at.compiled = performance.now(); }, error => { at.failed = String(error); }); }
  if (!at.card || performance.now() < 3000) requestAnimationFrame(look);
}; requestAnimationFrame(look); })()</script>"""


# What was asked for when: name, asked, sent, first answer, all there.
TIMELINE = """[...performance.getEntriesByType('navigation'), ...performance.getEntriesByType('resource')].slice(0, 60).map(e =>
  [e.name.split('/').pop().slice(-24), ...[e.startTime, e.requestStart, e.responseStart, e.responseEnd].map(Math.round), e.decodedBodySize])
  .concat(performance.getEntriesByType('longtask').map(e => ['long', Math.round(e.startTime), Math.round(e.duration)]))"""


def with_marks(client, folder):
    marked = pathlib.Path(folder) / "window"

    def put(source, target):
        try:
            os.link(source, target)
        except OSError:
            shutil.copy2(source, target)
    shutil.copytree(client, marked, copy_function=put)
    page = (marked / "index.html").read_text(encoding="utf-8")
    (marked / "index.html").unlink()
    if page.count('<meta charset="utf-8">') != 1:
        stop("the page's first line looks different")
    (marked / "index.html").write_text(page.replace('<meta charset="utf-8">', '<meta charset="utf-8">' + MARKS), encoding="utf-8")
    return marked


def first_start(page, note, began):
    """Nothing is kept yet. From the moment Relay was started: a page's own clock begins again when it loads itself
    a second time, as the present window does, and then leaves out the wait for Relay's first answer."""
    time.sleep(1)
    load = trying.loading(page)
    opened = page.evaluate("performance.timeOrigin") - began * 1000
    note("very first start, this page asked for", opened)
    note("very first start, first words or pictures", opened + (load.get("first_words_or_pictures") or 0))
    marks = page.evaluate("window.__startMarks") or {}
    note("very first start, the grey card", opened + (marks.get("card") or 0))
    if TIMELINE:
        print("timeline", json.dumps({"kind": page.evaluate("[performance.getEntriesByType('navigation')[0].type, history.length, document.referrer]"), "frames": marks.get("frames"), "files": page.evaluate(TIMELINE)}), flush=True)
    if marks.get("failed"):
        raise trying.Failed("the program was not compiled while it was read: " + marks["failed"])
    if (load.get("wasm_bytes") or 0) > 3e6:  # The present window has small ones too.
        note("very first start, the program had arrived", opened + load["wasm_here"])
        note("very first start, the program was compiled", opened + marks["compiled"])
        note("size of the program, MB", load["wasm_bytes"] / 1e6)


def sign_in(steps, server, note, began):
    steps.see("Continue as guest", 90)
    first_start(steps.page, note, began)
    steps.click("Continue as guest")
    steps.click("Saved servers and other options")
    steps.click("Sign in to a server")
    steps.write("input:not([type=password])", server.base)
    steps.click("Continue")
    steps.until("the password field", lambda: steps.page.evaluate("Boolean(document.querySelector('input[type=password]'))"))
    steps.write("input:not([type=password])", "Alex")
    steps.write("input[type=password]", ui.PASSWORD)
    steps.click("Sign in", last=True)
    community = f"document.querySelector('[aria-label*={json.dumps(ui.COMMUNITY)}]')"
    steps.until("the community in the list", lambda: steps.page.evaluate(f"Boolean({community})"), 60)
    time.sleep(2)
    steps.try_click("Accept and continue")
    steps.page.evaluate(f"{community}.click()")
    time.sleep(1)
    steps.try_click("Accept and continue")
    steps.until("the messages", lambda: steps.page.evaluate(READY))


class Window(ui.Walk):
    def stop(self, why):
        raise trying.Failed(why)


def switch(page, name, note, kind):
    before = processor_time(page)
    shown = page.evaluate(f"{SWITCH}({json.dumps(name)})")
    if shown is None:
        raise trying.Failed(f"channel {name} did not show")
    time.sleep(0.5)
    note(f"channel, {kind}: shown", shown)
    note(f"channel, {kind}: processor time", processor_time(page) - before)


def measure(page, note):
    page.call("Performance.setTimeDomain", timeDomain="threadTicks")
    page.call("Performance.enable")
    for name in ROOMS:
        switch(page, name, note, "first time")
    for _ in range(3):
        for name in ROOMS:
            switch(page, name, note, "again")
    switch(page, "general", lambda *_: None, "")
    text = "the quick brown fox jumps over it "
    page.evaluate(f"{trying.EDITOR}.focus()")
    before = processor_time(page)
    for letter in text:
        page.call("Input.dispatchKeyEvent", type="keyDown", key=letter, text=letter)
        page.call("Input.dispatchKeyEvent", type="keyUp", key=letter)
    time.sleep(0.5)
    note("typing, processor time per key", (processor_time(page) - before) / len(text))
    written = page.evaluate(f"{trying.EDITOR}.innerText")
    if text.strip() not in written:
        raise trying.Failed(f"typed something else: {written!r}")
    for _ in text:
        page.call("Input.dispatchKeyEvent", type="keyDown", key="Backspace", code="Backspace", windowsVirtualKeyCode=8)
        page.call("Input.dispatchKeyEvent", type="keyUp", key="Backspace", code="Backspace", windowsVirtualKeyCode=8)
    note("memory of the page's process, MB", page_memory())


def run(options, note):
    out, since = tempfile.mkdtemp(prefix="measure-"), time.time()
    programs, windows = trying.Programs(out), trying.Programs(out)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        options.client = with_marks(options.client, folder)
        try:
            for number in range(options.first):
                options.web_port = ui.free_port()
                with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as empty:
                    with (trying.on_windows if WINDOWS else trying.on_linux)(windows, options, empty) as (page, _, began):
                        Window(page, out).see("Continue as guest", 90)
                        first_start(page, note, began)
                        windows.stop()
                        windows.started.clear()
                    time.sleep(3)
            if not options.starts:
                return
            port, options.web_port = ui.free_port(), ui.free_port()
            server = ui.Server(port)
            programs("server", [str(options.programs / ("relay-server.exe" if WINDOWS else "relay-server")), "--bind",
                                "127.0.0.1", "--port", str(port), "--udp-port", "0", "--data", os.path.join(folder, "server"),
                                "--name", ui.COMMUNITY])
            server.seed()
            alex = server.call("POST", "/api/login", payload={"username": "Alex", "password": ui.PASSWORD})["token"]
            for name in ROOMS:
                server.call("POST", "/api/channels", alex, {"name": name, "kind": "text"})
            channels = {c["name"]: c["id"] for c in server.call("GET", "/api/bootstrap", alex)["channels"]}
            database = sqlite3.connect(os.path.join(folder, "server", "relay.sqlite3"), timeout=20, isolation_level=None)
            for number in range(40):
                for name in ["general", *ROOMS]:
                    # The server lets nobody write this fast; here it forgets that we just did.
                    database.execute("DELETE FROM message_send_log")
                    server.call("POST", "/api/messages", (alex, server.mira)[number % 3 == 0], {
                        "content": f"Line {number} in {name} with **bold**, `code` and a :smile:",
                        "client_id": ui.uuid.uuid4().hex, "channel_id": channels[name]})
            database.close()
            print(f"{time.time() - since:.0f} s: the server is filled", flush=True)
            for number in range(options.starts + 1):
                with (trying.on_windows if WINDOWS else trying.on_linux)(windows, options, folder) as (page, _, began):
                    steps = Window(page, out)
                    try:
                        if number == 0:
                            sign_in(steps, server, note, began)
                            time.sleep(8)  # Lets it write the kept picture and the account.
                        else:
                            steps.until("the page", lambda: page.evaluate("location.pathname.startsWith('/channels')"), 60)
                            note("start, usable", page.evaluate(USABLE) - began * 1000)
                            time.sleep(8)
                            painted = page.evaluate(PAINTED)
                            if painted:
                                note("start, first words or pictures", painted - began * 1000)
                            if number == options.starts:
                                measure(page, note)
                    except Exception:
                        page.picture(os.path.join(out, "failed.png"))
                        print((page.evaluate("document.body.innerText") or "")[:1500])
                        raise
                    finally:
                        if WINDOWS:  # As with the button in the corner, so that it writes what it keeps.
                            subprocess.run(["taskkill", "/PID", str(windows.started[-1].pid)], capture_output=True)
                        else:
                            windows.started[-1].terminate()
                        with contextlib.suppress(subprocess.TimeoutExpired):
                            windows.started[-1].wait(15)
                        windows.stop()
                        windows.started.clear()
                        print(f"{time.time() - since:.0f} s: start {number} is over", flush=True)
                        time.sleep(3)
        finally:
            windows.stop()
            programs.stop()


def table(paths):
    """The middle of each run, then the middle of the runs, and in brackets their span and number."""
    runs = {}
    for path in sorted(paths):
        for name, values in json.loads(pathlib.Path(path).read_text(encoding="utf-8")).items():
            for kind, numbers in values.items():
                runs.setdefault(kind, {}).setdefault(name, []).append(statistics.median(numbers))
    names = sorted({name for of in runs.values() for name in of})
    print("| | " + " | ".join(names) + " |\n|" + " --- |" * (len(names) + 1))
    for kind, of in runs.items():
        def short(value):
            return f"{value:.0f}" if value >= 20 else f"{value:.1f}"

        cells = [f"{short(statistics.median(of[n]))} ({short(min(of[n]))}-{short(max(of[n]))}, {len(of[n])})" if n in of else "-"
                 for n in names]
        print(f"| {kind} | " + " | ".join(cells) + " |")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--table", nargs="+")
    parser.add_argument("--programs", type=lambda path: pathlib.Path(path).resolve())
    parser.add_argument("--client", type=lambda path: pathlib.Path(path).resolve())
    parser.add_argument("--out", help="is added to, under the name")
    parser.add_argument("--name")
    parser.add_argument("--first", type=int, default=6, help="starts with nothing kept, before the signed-in ones")
    parser.add_argument("--starts", type=int, default=int(os.environ.get("STARTS", "5")), help="signed-in starts; 0 measures only the first ones")
    parser.add_argument("--browser")
    options = parser.parse_args()
    if options.table:
        return table(options.table)
    if not (options.programs and options.client and options.out and options.name):
        parser.error("needs --programs, --client, --out and --name")
    options.scale, options.size, values = "", "1440,900", {}
    try:
        run(options, lambda kind, value: values.setdefault(kind, []).append(round(value, 1)))
    except (trying.Failed, RuntimeError, OSError) as error:
        stop(f"{options.name}: {error}")
    path = pathlib.Path(options.out)
    kept = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}
    path.write_text(json.dumps(kept | {options.name: values}, indent=1), encoding="utf-8")
    print(options.name, json.dumps(values), flush=True)


if __name__ == "__main__":
    main()
