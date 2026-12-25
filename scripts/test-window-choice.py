#!/usr/bin/env python3
"""Relay has two windows: the new one and the previous one to go back to.

    scripts/build-web-ui.sh --out web
    cargo build --locked -p relay-server -p relay-client --no-default-features \
        --features relay-client/web-ui-loopback,relay-client/qa-loopback-identity --bin relay-server --bin relay-web
    python3 scripts/test-window-choice.py --client web --bin target/debug --out shots

A person changes to the previous window in the settings and back again, and is
still signed in with the same unsent draft. Then the new window is broken in
several ways, each time as a member of an updated Relay would meet it: nobody
can click anything, and the previous window must come by itself, signed in. The
next start shows it at once, and the settings say what happened.

On Windows --bin is a folder with relay.exe and relay-server.exe as they are
shipped, and Relay's own window is driven (.github/workflows/test-copy.yml).

Standard library, Chrome or Chromium. Everything runs on 127.0.0.1 in a
temporary folder and is stopped at the end.
"""

import argparse
import contextlib
import importlib.util
import json
import os
import pathlib
import re
import shutil
import signal
import sys
import tempfile
import time
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
WINDOWS = os.name == "nt"


def load(path):
    spec = importlib.util.spec_from_file_location(path.stem.replace("-", "_"), path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ui = load(HERE / "test-web-ui.py")

PAGE = "index-rust.html"
DRAFT = "Not sent yet"
# Only the new window's page names its own files.
IS_NEW = "Boolean(document.querySelector('meta[name=relay-own-files]'))"
TEXT_FIELD = "document.querySelector('[contenteditable=true][role=textbox]')"


def own_file(client, end):
    folder = re.search(r'relay-own-files" content="/([^"]+)"', (client / PAGE).read_text(encoding="utf-8"))[1]
    return client / folder / end


def replace(path, content):
    # The files are shared with the whole copy: a new one, not a change to it.
    path.unlink()
    path.write_bytes(content)


def damage(what, client):
    """A new window that does not work, in one way a person could meet."""
    # Under a new name, as in a new version: the browser keeps the old files.
    old = own_file(client, "app.js").parent
    new = old.with_name("own-" + what)
    old.rename(new)
    replace(client / PAGE, (client / PAGE).read_bytes().replace(old.name.encode(), new.name.encode()))
    page, program, script = client / PAGE, own_file(client, "app_bg.wasm"), own_file(client, "app.js")
    if what == "nothing-on-the-page":
        # As in Relay 2.0.9: no fault is said, the window just stays empty.
        replace(page, b'<!doctype html><html><head><meta name="relay-own-files" content="/"></head><body></body></html>')
    elif what == "program-cut-short":
        replace(program, program.read_bytes()[:200_000])
    elif what == "files-missing":
        shutil.rmtree(program.parent)
    elif what == "script-stops":
        replace(script, b'throw new Error("does not work here");')
    elif what == "gone-again":
        # Comes up and fails some seconds later, at every loading.
        text = page.read_text(encoding="utf-8")
        assert "</body>" in text
        fault = "<script nonce=\"{{CSP_NONCE_PLACEHOLDER}}\">setTimeout(() => window.__relayCrash(new Error('later'), true), 9000)</script>"
        replace(page, text.replace("</body>", fault + "</body>").encode())
    elif what == "hangs":
        # Nothing runs in the page any more, not even what tells Relay how it is.
        text = page.read_text(encoding="utf-8")
        assert "<body>" in text
        replace(page, text.replace("<body>", '<body><script nonce="{{CSP_NONCE_PLACEHOLDER}}">for (;;);</script>').encode())


DAMAGES = ("nothing-on-the-page", "program-cut-short", "files-missing", "script-stops", "gone-again")
if WINDOWS:  # A browser tab that hangs cannot be told to load another page; Relay's window can.
    DAMAGES += ("hangs",)


class Page:
    """The page in Relay's window. Another window means another page there."""

    def __init__(self, find):
        self.find, self.now = find, find()

    def __getattr__(self, name):
        def ask(*args, **named):
            for last in (False, False, False, True):  # A page that hangs takes 30 seconds each time.
                try:
                    return getattr(self.now, name)(*args, **named)
                except (RuntimeError, OSError) as error:
                    if last or (isinstance(error, RuntimeError) and "closed the connection" not in str(error)):
                        raise
                    time.sleep(1)
                    self.now = self.find()

        return ask


class Person:
    """One installation: the same data and browser at each start."""

    def __init__(self, options, binaries, folder, out):
        self.options, self.binaries, self.folder, self.out = options, binaries, folder, out
        self.web, self.count, self.steps = ui.free_port(), 0, None
        self.relay = self.address = None

    def start(self, programs, client):
        if WINDOWS:
            return self.start_relay(client)
        options = argparse.Namespace(client=str(client), browser=self.options.browser)
        env = {"RELAY_DEV_VAULT": f"{self.folder}/vault"}
        page, self.address = ui.window(programs, self.binaries, options, self.folder, env, self.web)
        if self.steps:
            self.count = self.steps.count
        self.steps = ui.Walk(page, self.out, self.count)
        page.call("Page.enable")
        return self.steps

    def start_relay(self, client):
        trying = load(HERE.parent / "ui/window/scripts/try-window.py")
        self.running = trying.Programs(self.out)
        options = argparse.Namespace(client=client, programs=self.binaries, scale="")
        self.relay = trying.on_windows(self.running, options, self.folder)
        self.relay.__enter__()
        program = self.running.started[-1]
        if self.steps:
            self.count = self.steps.count
        self.steps = ui.Walk(Page(lambda: trying.find_page(9333, 90, program)), self.out, self.count)
        return self.steps

    def stop(self, programs):
        if WINDOWS:
            # Ended before it says so, twice, is a Relay that does not start, and the next one asks what to do.
            deadline = time.time() + 15
            while time.time() < deadline and "the interface is up" not in self.log().rpartition("window: showing the")[2]:
                time.sleep(0.5)
            self.running.stop()
            self.relay.__exit__(None, None, None)
            self.relay = None
            # The browser ends a little after Relay.
            with contextlib.suppress(OSError):
                while urllib.request.urlopen("http://127.0.0.1:9333/json", timeout=5):
                    time.sleep(0.5)
        else:
            programs.stop("window", "browser")

    def log(self):
        path = pathlib.Path(self.folder, "profile", "logs", "relay.log")
        return path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""

    def explain(self):
        """What Relay itself says, after a step that failed. It must not run on into the next check either."""
        print("choice:", self.choice())
        if WINDOWS and self.relay:
            self.stop(None)
            print(pathlib.Path(self.out, "relay-own.log").read_text(encoding="utf-8", errors="replace")[-6000:], flush=True)

    def visit(self):
        if not WINDOWS:  # Relay's own window goes there by itself.
            self.steps.page.call("Page.navigate", url=self.address)

    @property
    def choice_file(self):
        return pathlib.Path(self.folder, *(["profile"] if WINDOWS else []), "config", "window-choice.json")

    def choice(self):
        return json.loads(self.choice_file.read_text(encoding="utf-8")) if self.choice_file.exists() else None


def inside(steps, new, seconds=60):
    """The wanted window, signed in: the community is in its list."""
    kind = "new" if new else "previous"
    steps.until(
        f"the {kind} window, signed in",
        lambda: steps.page.evaluate(IS_NEW) == new
        and steps.page.evaluate(
            f"location.pathname.startsWith('/channels') && Boolean(document.querySelector('[aria-label*={json.dumps(ui.COMMUNITY)}]'))"
        ),
        seconds,
    )


def open_community(steps):
    steps.until(
        "the text field",
        lambda: steps.page.evaluate(f"Boolean({TEXT_FIELD})")
        or (
            steps.page.evaluate(f"document.querySelector('[aria-label*={json.dumps(ui.COMMUNITY)}]')?.click()"),
            time.sleep(1),
        )[0],
    )


def change(steps, button):
    steps.click("User settings")
    steps.click("Advanced")
    steps.click(button)
    # The same words on the button of the question.
    steps.until("the question", lambda: steps.has(button + "?"))
    time.sleep(0.5)
    steps.done(button.replace(" ", "-").lower())
    steps.click(button, last=True)


def slow_first_start(person, programs, client):
    """Relay is closed right after the first change, and the server answers late at the next start: the draft stays."""
    change(person.steps, "Use the previous window")
    person.stop(programs)
    server = next(process for name, process in programs.started if name == "server")
    os.kill(server.pid, signal.SIGSTOP)
    try:
        steps = person.start(programs, client)
        person.visit()
        inside(steps, False)
        time.sleep(3)  # Longer than the window waits before it writes down what it changed.
    finally:
        os.kill(server.pid, signal.SIGCONT)
    open_community(steps)
    steps.until("the draft after a slow start", lambda: DRAFT in (steps.page.evaluate(f"{TEXT_FIELD}?.innerText") or ""))
    steps.done("draft-after-a-slow-start")
    change(steps, "Use the new window")
    inside(steps, True)
    return steps


def by_choice(person, programs, server, client):
    steps = person.start(programs, client)
    if WINDOWS:
        # Sent to an address while it loads for the first time, the page stays empty.
        steps.see("Sign in to a server", 90)
        person.address = steps.page.evaluate("location.href")
    ui.sign_in(steps, server, person.address)
    inside(steps, True)
    open_community(steps)
    # An open community asks for a yes the first time.
    steps.click("Accept and continue")
    steps.page.evaluate(f"{TEXT_FIELD}.focus()")
    steps.page.call("Input.insertText", text=DRAFT)
    time.sleep(2)
    if not WINDOWS:
        steps = slow_first_start(person, programs, client)
    for new, button in ((False, "Use the previous window"), (True, "Use the new window")):
        change(steps, button)
        inside(steps, new)
        open_community(steps)
        steps.until("the draft", lambda: DRAFT in (steps.page.evaluate(f"{TEXT_FIELD}?.innerText") or ""))
        steps.done("new-window" if new else "previous-window")
    # The choice is kept over a restart.
    change(steps, "Use the previous window")
    inside(steps, False)
    person.stop(programs)
    steps = person.start(programs, client)
    person.visit()
    inside(steps, False)
    steps.done("previous-window-kept")
    change(steps, "Use the new window")
    inside(steps, True)
    person.stop(programs)


def by_itself(person, programs, client, what):
    broken = pathlib.Path(person.folder, "client-" + what)
    shutil.copytree(client, broken, copy_function=os.link)
    damage(what, broken)
    steps = person.start(programs, broken)
    began = time.time()
    person.visit()
    inside(steps, False, 90)
    seconds = time.time() - began
    if not (person.choice() or {}).get("failed"):
        steps.stop("Relay did not write down that the new window failed")
    steps.done(f"{what}-went-back")
    person.stop(programs)
    steps = person.start(programs, broken)
    began = time.time()
    person.visit()
    inside(steps, False, 20)
    steps.click("User settings")
    steps.click("Advanced")
    steps.see("went back to the previous one by itself")
    steps.done(f"{what}-next-start")
    person.stop(programs)
    # The next version tries again.
    person.choice_file.write_text(json.dumps({**person.choice(), "failed": "0.0.1"}), encoding="utf-8")
    print(f"   {what}: the previous window after {seconds:.0f} seconds", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("only", nargs="*", help=f"only these: choice {' '.join(DAMAGES)}")
    parser.add_argument("--client", required=True, help="folder from build-web-ui.sh, with both windows")
    parser.add_argument("--bin", required=True, help="folder with relay-server and relay-web")
    parser.add_argument("--out", required=True, help="folder for pictures and logs")
    parser.add_argument("--browser")
    options = parser.parse_args()
    out = os.path.abspath(options.out)
    os.makedirs(out, exist_ok=True)
    client = pathlib.Path(options.client).resolve()
    if not (client / PAGE).is_file():
        sys.exit(f"there is no {PAGE} in {client}")
    binaries = pathlib.Path(options.bin).resolve()
    # Beside the client, so that copies of it can share its files.
    with tempfile.TemporaryDirectory(dir=client.parent, ignore_cleanup_errors=True) as folder, ui.Programs(out) as programs:
        port = ui.free_port()
        server = ui.Server(port)
        programs(
            "server",
            [str(binaries / "relay-server"), "--bind", "127.0.0.1", "--port", str(port)]
            + ["--udp-port", "0", "--data", f"{folder}/server", "--name", ui.COMMUNITY],
        )
        server.seed()
        person = Person(options, binaries, folder, out)
        try:
            by_choice(person, programs, server, client)
            for what in DAMAGES:
                if not options.only or what in options.only:
                    by_itself(person, programs, client, what)
        except BaseException:
            person.explain()
            raise
        print("both windows work, and the previous one comes when the new one does not")


if __name__ == "__main__":
    main()
