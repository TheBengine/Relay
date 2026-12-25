#!/usr/bin/env python3
"""Start the built interface against a real server and use it in a browser.

    scripts/build-web-ui.sh --out web
    cargo build --locked -p relay-server -p relay-client --no-default-features \
        --features relay-client/web-ui-loopback --bin relay-server --bin relay-web
    xvfb-run -a python3 scripts/test-web-ui.py --client web --bin target/debug --out shots

It fails when the window does not start, cannot sign in, does not carry a
message each way, cannot join a call, or stops with an error on the way through a
community and the settings. Relay 2.0.9 was shipped with a window that stopped at start: types and
unit tests alone do not show that.

Standard library only, plus a Chrome or Chromium (`--browser`). Everything runs
on 127.0.0.1 in a temporary folder and is stopped at the end.
"""

import argparse
import importlib.util
import json
import os
import pathlib
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
import uuid

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("web_ui_proof", HERE / "web-ui-proof.py")
proof = importlib.util.module_from_spec(spec)
spec.loader.exec_module(proof)

PASSWORD = "Only-For-This-Test-2026!"
COMMUNITY = "The Commons"
HELLO = "Hello from the server side."
REPLY = "Hello from the window."

# Devices for a machine without a sound card: they swallow sound; the first
# gives silence and the second gives noise.
DEVICES = ("relay_test_one", "relay_test_two")
ASOUNDRC = """
pcm.relay_test_one { type null hint { show on description "relay_test_one" } }
pcm.relay_test_two {
  type file slave.pcm null file /dev/null infile /dev/urandom format raw
  hint { show on description "relay_test_two" }
}
"""

# What the browser answers when the page is just being replaced.
LOADING = ("navigated or closed", "context was destroyed", "Cannot find context", "default execution context")

# Runs before the page's own code: everything that went wrong, for the end.
WATCH = """
window.__problems = [];
const add = (kind, value) => window.__problems.push(kind + ': ' + String((value && value.stack) || value).slice(0, 600));
addEventListener('error', event => event.message && add('error', event.error || event.message));
addEventListener('unhandledrejection', event => add('unhandled rejection', event.reason));
const consoleError = console.error;
console.error = (...parts) => {
  const text = parts.map(part => String((part && part.stack) || part)).join(' ');
  if (/Minified React error|Maximum update depth|is not a function|Cannot read propert/.test(text)) add('console', text);
  consoleError.apply(console, parts);
};
"""

# A click where a person would click: in the middle of what carries the text,
# once it can be used, stands still and nothing covers it.
CLICK = """(async (text, last) => {
  const shown = node => { const box = node.getBoundingClientRect(); return box.width > 0 && box.height > 0; };
  const label = node => (node.innerText || node.getAttribute('aria-label') || '').trim();
  const all = [...document.querySelectorAll('body *')].filter(node =>
    shown(node) && (label(node) === text || node.getAttribute('aria-label') === text));
  // The row around a button often has the same text; take the innermost.
  const hits = all.filter(node => !all.some(other => other !== node && node.contains(other)));
  const hit = last ? hits[hits.length - 1] : hits[0];
  if (!hit || hit.closest(':disabled, [aria-disabled=true]')) return null;
  hit.scrollIntoView({block: 'center'});
  const middle = () => { const box = hit.getBoundingClientRect(); return [box.x + box.width / 2, box.y + box.height / 2]; };
  const before = middle();
  await new Promise(done => setTimeout(done, 150));
  const [x, y] = middle();
  if (Math.abs(x - before[0]) + Math.abs(y - before[1]) > 1) return null;
  const top = document.elementFromPoint(x, y);
  return top && (hit.contains(top) || top.contains(hit)) ? [x, y] : null;
})"""


GIVEN, GIVING = set(), threading.Lock()


def free_port():
    """Never the same twice: tests run side by side, and a port is free again until its server starts."""
    with GIVING:
        while True:
            with socket.socket() as probe:
                probe.bind(("127.0.0.1", 0))
                port = probe.getsockname()[1]
            if port not in GIVEN:
                GIVEN.add(port)
                return port


def browser_path(chosen):
    for name in [chosen, "google-chrome", "chromium", "chromium-browser", "/opt/pw-browsers/chromium"]:
        if name and shutil.which(name):
            return shutil.which(name)
    sys.exit("no Chrome or Chromium found; name one with --browser")


class Server:
    def __init__(self, port):
        self.base = f"http://127.0.0.1:{port}"

    def call(self, method, path, token=None, payload=None):
        headers = {"Content-Type": "application/json"}
        if token:
            headers["Authorization"] = "Bearer " + token
        data = None if payload is None else json.dumps(payload).encode()
        for _ in range(20):
            request = urllib.request.Request(self.base + path, data=data, headers=headers, method=method)
            try:
                with urllib.request.urlopen(request, timeout=10) as reply:
                    body = reply.read()
                    return json.loads(body) if body else None
            except urllib.error.HTTPError as error:
                if error.code != 429:
                    raise RuntimeError(f"{method} {path}: {error.code} {error.read()[:300]}") from error
                time.sleep(1.5)
        raise RuntimeError(f"{method} {path}: too many requests")

    def wait(self):
        for _ in range(150):
            try:
                self.call("GET", "/health")
                break
            except (OSError, RuntimeError):
                time.sleep(0.2)

    def owner(self):
        return self.call("POST", "/api/register", payload={"username": "Alex", "password": PASSWORD})["token"]

    def seed(self):
        self.wait()
        alex = self.owner()
        invite = self.call("POST", "/api/invites", alex)["code"]
        mira = self.call(
            "POST", "/api/register", payload={"username": "Mira", "password": PASSWORD, "invite": invite}
        )["token"]
        boot = self.call("GET", "/api/bootstrap", alex)
        # Open, so this script can read what the window sends.
        revision = (boot.get("protection") or {}).get("revision", 0)
        self.call("PUT", "/api/protection", alex, {"level": "open", "expected_revision": revision})
        voice = next((c["name"] for c in boot["channels"] if c["kind"] == "voice"), None)
        if not voice:
            voice = "Lounge"
            self.call("POST", "/api/channels", alex, {"name": voice, "kind": "voice"})
        # A second one, to move to while in a call.
        self.other_voice = "Second room"
        self.call("POST", "/api/channels", alex, {"name": self.other_voice, "kind": "voice"})
        self.voice = voice
        self.mira = mira
        self.general = next(c["id"] for c in boot["channels"] if c["name"] == "general")

    def say(self, text):
        message = {"content": text, "client_id": uuid.uuid4().hex, "channel_id": self.general}
        self.call("POST", "/api/messages", self.mira, message)

    def seat(self):
        """Alex in a call as others see it: the room, muted, deafened."""
        boot = self.call("GET", "/api/bootstrap", self.mira)
        rooms = {channel["id"]: channel["name"] for channel in boot["channels"]}
        for member in boot.get("voice_members", []):
            if member["user"]["username"] == "Alex":
                return rooms.get(member["channel_id"]), member["muted"], member["deafened"]
        return None

    def heard(self, text):
        found = self.call("GET", f"/api/messages?channel_id={self.general}", self.mira)
        return text in json.dumps(found)


class Walk:
    """The steps, each with a picture, stopping at the first that fails."""

    def __init__(self, page, out, count=0):
        self.page, self.out, self.count = page, out, count

    def has(self, text):
        return self.page.evaluate(f"Boolean(document.body && document.body.innerText.includes({json.dumps(text)}))")

    @staticmethod
    def quietly(test):
        try:
            return test()
        except RuntimeError as error:
            # Asked while the page was loading: not yet.
            if any(text in str(error) for text in LOADING):
                return False
            raise

    def until(self, what, test, seconds=40):
        deadline = time.time() + seconds
        while time.time() < deadline:
            if self.quietly(test):
                return
            time.sleep(0.25)
        self.stop(f"{what} did not happen within {seconds} seconds")

    def see(self, text, seconds=40):
        self.until(f'"{text}" on the page', lambda: self.has(text), seconds)

    def try_click(self, text, last=False, button="left"):
        spot = self.page.evaluate(f"{CLICK}({json.dumps(text)}, {json.dumps(last)})")
        if not spot:
            return False
        for kind in ("mouseMoved", "mousePressed", "mouseReleased"):
            self.page.call("Input.dispatchMouseEvent", type=kind, x=spot[0], y=spot[1], button=button, clickCount=1)
        return True

    def click(self, text, last=False, seconds=30, button="left"):
        self.until(f'a click on "{text}"', lambda: self.try_click(text, last, button), seconds)

    def in_call(self, server, room, muted, deafened=False):
        """In `room`, and the microphone stays as the person left it. The
        server sees a new seat as open until the first state arrives, so it
        is watched from there on."""
        wanted = (room, muted, deafened)
        deadline = time.time() + 20
        while server.seat() != wanted:
            if time.time() > deadline:
                self.stop(f"the call should be {wanted}, but is {server.seat()} (room, muted, deafened)")
            time.sleep(0.25)
        for _ in range(12):
            time.sleep(0.25)
            seat = server.seat()
            if seat != wanted:
                self.stop(f"the call went from {wanted} to {seat} by itself")

    def choose_device(self, menu, submenu, kind):
        """Picks a device in a menu of the call; Relay itself must then use it."""
        ask = "window.__relayHost.call('devices.list').then(list => { window.__devices = list; })"
        chosen = {"input": "selectedAudioInputId", "output": "selectedAudioOutputId"}[kind]
        for name in DEVICES:
            self.click(menu)
            self.click(submenu)
            self.see(name)
            self.click(name, last=True)

            def used():
                self.page.evaluate(f"void {ask}")
                return name in (self.page.evaluate(f"window.__devices?.{chosen}") or "")

            self.until(f"Relay's switch to {name}", used)
            self.done(f"{kind}-{name}")
            self.key("Escape", 27)
            self.key("Escape", 27)
            time.sleep(0.5)

    def saved_sound(self):
        """Relay's own saved voice settings."""
        self.page.evaluate(
            "void window.__relayHost.call('audio.settings.get').then(all => { window.__sound = all.saved; })"
        )
        time.sleep(0.3)
        return self.page.evaluate("window.__sound")

    def change_sound(self):
        """The volumes, noise filter, level and push-to-talk in the menus of a
        call are Relay's own, start at what is saved and change nothing else."""
        before = self.saved_sound()
        value = lambda label: self.page.evaluate(
            f"Number(document.querySelector('[role=slider][aria-label=\"{label}\"]')?.getAttribute('aria-valuenow'))"
        )
        wanted = dict(before)
        for menu, label, key in (
            ("Input settings", "Input volume", "microphone_gain"),
            ("Output settings", "Output volume", "playback_volume"),
        ):
            self.click(menu)
            self.see(label)
            now = round(before[key] * 100)
            self.until(f"{label} at the saved {now}%", lambda: round(value(label)) == now)
            self.page.evaluate(f"document.querySelector('[role=slider][aria-label=\"{label}\"]').focus()")
            for _ in range(3):
                self.key("PageDown", 34)
            wanted[key] = (now - 30) / 100
            if key == "microphone_gain":
                meter = "document.querySelector('[role=meter]')?.getAttribute('aria-valuenow')"
                self.until("a moving input level", lambda: int(self.page.evaluate(meter) or 0) > 0)
            self.until(f"{label} in Relay", lambda: abs(self.saved_sound()[key] - wanted[key]) < 0.001)
            self.done(key)
            self.key("Escape", 27)
            time.sleep(0.5)
        self.click("Input settings")
        self.click("Noise suppression")
        self.click("None", last=True)
        wanted["noise_suppression"] = False
        self.until("the noise filter off in Relay", lambda: self.saved_sound()["noise_suppression"] is False)
        self.done("noise")
        self.key("Escape", 27)
        self.key("Escape", 27)
        time.sleep(0.5)
        for mode in ("push_to_talk", before["transmission"]):
            self.click("Mute microphone", last=False, button="right")
            self.click("Push-to-talk")
            self.until(f"{mode} in Relay", lambda: self.saved_sound()["transmission"] == mode)
            self.done(f"mode-{mode}")
            self.key("Escape", 27)
            time.sleep(0.5)
        after = self.saved_sound()
        changed = {
            key: after[key]
            for key in after
            if after[key] != wanted[key] and not (isinstance(after[key], float) and abs(after[key] - wanted[key]) < 0.001)
        }
        if changed:
            self.stop(f"the menus also changed {changed}")

    def listen_to_myself(self):
        """The test microphone gives noise, so the meter must move; it goes
        away again with the test."""
        meter = "[...document.querySelectorAll('[data-flx=\"relay.voice.listen\"] [role=meter]')].pop()"
        self.click("Listen to Myself", last=True)
        self.see("Stop Listening")
        self.until("a moving meter", lambda: float(self.page.evaluate(f"{meter}?.getAttribute('aria-valuenow')") or 0) > 0.2)
        self.done("listen-to-myself")
        self.click("Stop Listening", last=True)
        self.until("the end of the meter", lambda: not self.page.evaluate(f"Boolean({meter})"))

    def write(self, field, text):
        """Types into the last such field of the open dialog, over what is there."""
        find = f"[...document.querySelectorAll({json.dumps('[role=dialog] ' + field)})].pop()"
        self.until(
            f"the field {field}",
            lambda: self.page.evaluate(f"(field => {{ field?.focus(); field?.select(); return Boolean(field); }})({find})"),
        )
        self.page.call("Input.insertText", text=text)
        self.until("the text in the field", lambda: self.page.evaluate(f"({find})?.value") == text)

    def key(self, name, code):
        for kind in ("keyDown", "keyUp"):
            extra = {"text": "\r"} if name == "Enter" and kind == "keyDown" else {}
            self.page.call(
                "Input.dispatchKeyEvent", type=kind, key=name, code=name, windowsVirtualKeyCode=code, **extra
            )

    def done(self, name):
        self.count += 1
        self.page.picture(os.path.join(self.out, f"{self.count}-{name}.png"))
        problems = self.page.evaluate("window.__problems") or []
        if problems:
            self.stop("the page reported errors:\n  " + "\n  ".join(problems))
        print("ok", name, flush=True)

    def stop(self, why):
        self.page.picture(os.path.join(self.out, "failed.png"))
        text = self.page.evaluate("document.body && document.body.innerText") or ""
        problems = self.page.evaluate("window.__problems") or []
        sys.exit(f"FAILED: {why}\nerrors: {problems}\npage text:\n{text[:2000]}")


def sign_in(steps, server, address):
    """Alex signs in to the community, from the first page."""
    page = steps.page
    page.call("Page.enable")
    page.call("Page.addScriptToEvaluateOnNewDocument", source=WATCH)
    page.call("Page.navigate", url=address)

    steps.see("Continue as guest", 60)
    steps.done("start")

    steps.click("Continue as guest")
    steps.click("Saved servers and other options")
    steps.click("Sign in to a server")
    steps.write("input:not([type=password])", server.base)
    steps.click("Continue")
    steps.until("the password field", lambda: page.evaluate("Boolean(document.querySelector('input[type=password]'))"))
    steps.write("input:not([type=password])", "Alex")
    steps.write("input[type=password]", PASSWORD)
    steps.done("sign-in")
    in_app = lambda: page.evaluate("location.pathname.startsWith('/channels')")
    # An unoptimised server on a busy machine can be slower than the window waits.
    for _ in range(4):
        steps.click("Sign in", last=True)
        deadline = time.time() + 20
        while time.time() < deadline and not steps.quietly(in_app):
            time.sleep(0.5)
        if steps.quietly(in_app):
            break
    steps.until("the sign-in", in_app)
    steps.until(
        "the community in the list",
        lambda: page.evaluate(f"Boolean(document.querySelector('[aria-label*={json.dumps(COMMUNITY)}]'))"),
    )
    steps.done("signed-in")


def walk(page, server, address, out):
    steps = Walk(page, out)
    sign_in(steps, server, address)

    # An open community asks for a yes the first time.
    time.sleep(2)
    steps.try_click("Accept and continue")
    server.say(HELLO)
    page.evaluate(f"document.querySelector('[aria-label*={json.dumps(COMMUNITY)}]').click()")
    steps.see(HELLO)
    steps.done("community")

    page.evaluate("document.querySelector('[contenteditable=true][role=textbox]').focus()")
    page.call("Input.insertText", text=REPLY)
    steps.key("Enter", 13)
    steps.until("the window's message on the server", lambda: server.heard(REPLY))
    steps.done("message-sent")

    # There is no sound card here; the call itself still starts and ends.
    steps.click(server.voice)
    steps.until("the call", lambda: steps.has("In voice chat") or (steps.try_click("Skip") and False), 60)
    time.sleep(2)
    steps.done("call")
    steps.choose_device("Input settings", "Input device", "input")
    steps.choose_device("Output settings", "Output device", "output")
    steps.change_sound()
    steps.click("Disconnect")
    steps.until("the end of the call", lambda: not steps.has("In voice chat"))

    # What the person muted stays muted: in the next call, in another room and
    # while deafened.
    steps.click(server.voice)
    steps.in_call(server, server.voice, False)
    steps.click("Mute microphone")
    steps.in_call(server, server.voice, True)
    steps.done("muted")
    steps.click("Disconnect")
    steps.until("the end of the muted call", lambda: server.seat() is None)
    time.sleep(2)
    steps.click(server.voice)
    steps.in_call(server, server.voice, True)
    steps.done("still-muted")
    steps.click(server.other_voice)
    steps.in_call(server, server.other_voice, True)
    steps.click("Deafen")
    steps.in_call(server, server.other_voice, True, True)
    steps.click("Disconnect")
    steps.until("the end of the deafened call", lambda: server.seat() is None)
    time.sleep(2)
    steps.click(server.voice)
    steps.in_call(server, server.voice, True, True)
    steps.click("Undeafen")
    steps.in_call(server, server.voice, True)
    steps.click("Unmute microphone")
    steps.in_call(server, server.voice, False)
    steps.done("mute-kept")
    steps.click("Disconnect")
    steps.until("the end of the last call", lambda: server.seat() is None)

    steps.click("User settings")
    steps.see("Profile customisation")
    for tab in ("Appearance", "Notifications", "Voice & video", "Keybinds", "Encryption", "Network"):
        steps.click(tab)
        time.sleep(1)
        if tab == "Voice & video":
            steps.listen_to_myself()
    steps.done("settings")


class Programs:
    """Starts programs that log to `out`, and stops them all at the end."""

    def __init__(self, out):
        self.out, self.started = out, []

    def __call__(self, name, command, env=None):
        with open(os.path.join(self.out, name + ".log"), "a", encoding="utf-8") as log:
            # Its own group, so what it starts itself ends with it.
            process = subprocess.Popen(command, stdout=log, stderr=subprocess.STDOUT, env=env, start_new_session=True)
        self.started.append((name, process))
        return process

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.stop()

    def stop(self, *names):
        """Stops the named programs, or all of them, the last started first."""
        ending = [process for name, process in reversed(self.started) if not names or name in names]
        self.started = [entry for entry in self.started if entry[1] not in ending]
        for process in ending:
            try:
                if os.name == "nt":  # There are no such groups.
                    process.terminate()
                else:
                    os.killpg(process.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
        for process in ending:
            try:
                process.wait(10)
            except subprocess.TimeoutExpired:
                process.kill()


def window(start, binaries, options, folder, env, web=None):
    """Relay's window in a browser: the page to drive and its address. The
    page keeps its own notes per port, `web`, as it does per installation."""
    web, devtools = web or free_port(), free_port()
    pathlib.Path(folder, ".asoundrc").write_text(ASOUNDRC, encoding="utf-8")
    own = {
        "HOME": folder,
        "RELAY_CONFIG_DIR": f"{folder}/config",
        "RELAY_CRYPTO_DIR": f"{folder}/crypto",
        "RELAY_PROFILE_DIR": f"{folder}/profile",
    }
    start(
        "window",
        [str(binaries / "relay-web"), "--client", os.path.abspath(options.client), "--loopback", str(web)],
        {**os.environ, **own, **env},
    )
    start(
        "browser",
        [browser_path(options.browser), "--headless=new", "--no-sandbox", "--disable-gpu", "--no-first-run"]
        + ["--lang=en-GB", "--window-size=1440,900", f"--user-data-dir={folder}/browser"]
        + [f"--remote-debugging-port={devtools}", "about:blank"],
    )
    for _ in range(120):
        try:
            listed = json.load(urllib.request.urlopen(f"http://127.0.0.1:{devtools}/json", timeout=5))
            urllib.request.urlopen(f"http://127.0.0.1:{web}/", timeout=5).close()
            page = next(entry for entry in listed if entry.get("type") == "page")
            return proof.Page(page["webSocketDebuggerUrl"]), f"http://127.0.0.1:{web}/"
        except (OSError, StopIteration):
            time.sleep(0.5)
    sys.exit(f"the window or the browser did not start; see the logs in {start.out}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--client", required=True, help="folder or web.zip from build-web-ui.sh")
    parser.add_argument("--bin", required=True, help="folder with relay-server and relay-web")
    parser.add_argument("--out", required=True, help="folder for pictures and logs")
    parser.add_argument("--browser")
    options = parser.parse_args()
    out = os.path.abspath(options.out)
    os.makedirs(out, exist_ok=True)
    binaries = pathlib.Path(options.bin).resolve()
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder, Programs(out) as start:
        port = free_port()
        server = Server(port)
        start(
            "server",
            [str(binaries / "relay-server"), "--bind", "127.0.0.1", "--port", str(port)]
            + ["--udp-port", "0", "--data", f"{folder}/server", "--name", COMMUNITY],
        )
        server.seed()
        page, address = window(start, binaries, options, folder, {})
        walk(page, server, address, out)
        print("the window starts, signs in and works")


if __name__ == "__main__":
    main()
