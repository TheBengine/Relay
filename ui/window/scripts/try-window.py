#!/usr/bin/env python3
"""The Rust window in the unchanged Relay program: starts, signs in, carries messages, opens settings.

    python3 scripts/try-window.py --client dist/window --programs <folder> --out shots

--programs is a folder with relay-server and, on Linux, relay-web (shown in a headless Chromium) or, on
Windows, relay.exe as published (its own WebView2). The program gets the window with its own option
`--client`; nothing in it is replaced.

Every step is tried, also after one that failed. In --out: a picture of each step, everything the page
wrote to its console (console.txt), the programs' logs and the measures (measures.json).
"""
import argparse
import contextlib
import importlib.util
import json
import os
import pathlib
import secrets
import socket
import subprocess
import sys
import tempfile
import time
import traceback
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
RELAY = HERE.parents[2] / "scripts"
WINDOWS = os.name == "nt"


def beside(name, folder=RELAY):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), folder / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ui = beside("test-web-ui")

# Runs before the page's own code and keeps what it writes, over a reload too.
WATCH = """(() => {
  const kept = () => { try { return JSON.parse(sessionStorage.getItem('__console') || '[]'); } catch { return []; } };
  const lines = window.__console = kept();
  const add = (kind, parts) => {
    if (lines.length < 500) lines.push(kind + ': ' + parts.map(part => String((part && part.stack) || part)).join(' ').slice(0, 1500));
    try { sessionStorage.setItem('__console', JSON.stringify(lines)); } catch {}
  };
  addEventListener('error', event => event.target && event.target !== window
    ? add('not loaded', [String(event.target.outerHTML).slice(0, 300)]) : /^ResizeObserver loop/.test(event.message) || add('uncaught', [event.error || event.message]), true); // Drawn a frame later; no fault.
  addEventListener('unhandledrejection', event => add('rejection', [event.reason]));
  for (const kind of ['error', 'warn', 'log', 'info']) {
    const own = console[kind];
    console[kind] = (...parts) => { add(kind, parts); own.apply(console, parts); };
  }
})()"""
FAULT = ("uncaught:", "rejection:", "panicked", "RuntimeError", "unreachable")

EDITOR = "document.querySelector('[contenteditable=true][role=textbox]')"
# From a click on a channel until its field is drawn, as in docs/DECISIONS.md: two frames after the last change.
SWITCH = """(async name => {
  const row = [...document.querySelectorAll('[data-flx="app.generic-channel-item.focus-target"]')]
    .find(node => (node.getAttribute('aria-label') || '').startsWith(name));
  if (!row) return null;
  const from = performance.now();
  row.click();
  while (performance.now() - from < 5000) {
    await new Promise(requestAnimationFrame);
    const field = document.querySelector('[contenteditable=true][role=textbox]');
    if (field && (field.getAttribute('aria-label') || '').includes(name)) {
      await new Promise(requestAnimationFrame);
      return performance.now() - from;
    }
  }
  return null;
})"""


class Failed(Exception):
    pass


class Steps(ui.Walk):
    """The same clicks as in Relay's own check; a step that fails does not end the run."""

    def __init__(self, page, out):
        super().__init__(page, out)
        self.failed, self.faults = [], 0

    def stop(self, why):
        raise Failed(why)

    @contextlib.contextmanager
    def step(self, name):
        self.count += 1
        began = time.time()
        why = None
        try:
            yield
            lines = self.page.evaluate("window.__console") or []
            faults = [line for line in lines if any(mark in line for mark in FAULT)]
            if len(faults) > self.faults:
                why = "the page reported: " + " // ".join(faults[self.faults:])[:1500]
            self.faults = len(faults)
        except (Failed, RuntimeError, OSError) as error:
            why = str(error)
        try:
            self.page.picture(os.path.join(self.out, f"{self.count}-{name}{'-failed' if why else ''}.png"))
        except (RuntimeError, OSError) as error:
            why = f"{why or ''} (no picture: {error})"
        with contextlib.suppress(RuntimeError, OSError):
            # What stands in the open dialog or the page, for whoever has the log only.
            words = self.page.evaluate("([...document.querySelectorAll('[role=dialog]')].pop() || document.body).innerText") or ""
            print(f"   {len(words)} letters, last: {' | '.join(words.split(chr(10)))[-160:]}")
        if why:
            self.failed.append(name)
        print(f"{'FAILED' if why else 'ok'} {name} {time.time() - began:.1f} s {why or ''}", flush=True)


class Programs:
    def __init__(self, out):
        self.out, self.started = out, []

    def __call__(self, name, command, env=None):
        log = open(os.path.join(self.out, name + ".log"), "a", encoding="utf-8")
        process = subprocess.Popen(command, stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, env=env)
        self.started.append(process)
        return process

    def stop(self):
        for process in reversed(self.started):
            process.terminate()
        for process in self.started:
            with contextlib.suppress(subprocess.TimeoutExpired):
                process.wait(10)


def find_page(port, seconds, started):
    """The page in the window, and how long it took to be there."""
    began = time.time()
    while time.time() - began < seconds:
        if started.poll() is not None:
            sys.exit(f"FAILED: the program ended with {started.returncode:#x}")
        with contextlib.suppress(OSError, ValueError):
            with urllib.request.urlopen(f"http://127.0.0.1:{port}/json", timeout=2) as answer:
                for entry in json.load(answer):
                    if entry.get("type") == "page" and ("relay" in entry["url"] or not WINDOWS):
                        return ui.proof.Page(entry["webSocketDebuggerUrl"])
        time.sleep(0.1)
    sys.exit(f"FAILED: no page answered within {seconds} seconds")


@contextlib.contextmanager
def on_windows(start, options, folder):
    """relay.exe itself. WebView2 hears of the port as in scripts/test-real-update.py: there everything is
    an administrator's program, and for those it follows a policy, not the environment."""
    import winreg

    port = 9333
    arguments = f"--remote-debugging-port={port} --lang=en-GB"
    if options.scale:
        arguments += f" --force-device-scale-factor={options.scale}"
    where = r"SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments"
    profile = pathlib.Path(folder) / "profile"
    for part in ("config", "encryption", "server-data"):
        (profile / part).mkdir(parents=True, exist_ok=True)
    if not (profile / "config/preferences.json").exists():
        (profile / "config/preferences.json").write_text(json.dumps({
            "username": "test", "close_to_tray": False,
            "audio": {"sounds_enabled": False, "input_device": "none", "output_device": "none"}}))
    env = {name: value for name, value in os.environ.items() if not name.upper().startswith("RELAY_")} | {
        "RELAY_PROFILE_DIR": str(profile), "RELAY_CONFIG_DIR": str(profile / "config"),
        "RELAY_CRYPTO_DIR": str(profile / "encryption"), "RELAY_SERVER_DATA_DIR": str(profile / "server-data"),
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": arguments}
    with winreg.CreateKeyEx(winreg.HKEY_LOCAL_MACHINE, where, 0, winreg.KEY_ALL_ACCESS) as key:
        winreg.SetValueEx(key, "relay.exe", 0, winreg.REG_SZ, arguments)
        try:
            began = time.time()
            program = start("relay", [str(options.programs / "relay.exe"), "--client", str(options.client)], env)
            yield find_page(port, 90, program), None, began
        finally:
            winreg.DeleteValue(key, "relay.exe")
            log = profile / "logs/relay.log"
            if log.exists():
                pathlib.Path(start.out, "relay-own.log").write_bytes(log.read_bytes())


@contextlib.contextmanager
def on_linux(start, options, folder):
    # The page keeps what it knows under its address: the same port for a second start.
    web, port = getattr(options, "web_port", None) or ui.free_port(), ui.free_port()
    env = {**os.environ, "HOME": folder, "RELAY_CONFIG_DIR": f"{folder}/config", "RELAY_CRYPTO_DIR": f"{folder}/crypto",
           "RELAY_PROFILE_DIR": f"{folder}/profile", "RELAY_DEV_VAULT": f"{folder}/vault"}
    start("relay", [str(options.programs / "relay-web"), "--client", str(options.client), "--loopback", str(web)], env)
    for _ in range(100):
        with contextlib.suppress(OSError):
            urllib.request.urlopen(f"http://127.0.0.1:{web}/", timeout=5).close()
            break
        time.sleep(0.2)
    program = start("browser", [
        ui.browser_path(options.browser), "--headless=new", "--no-sandbox", "--disable-gpu", "--no-first-run", "--lang=en-GB",
        f"--window-size={options.size}", f"--user-data-dir={folder}/browser", f"--remote-debugging-port={port}",
        *([f"--force-device-scale-factor={options.scale}"] if options.scale else []), "about:blank"])
    began = time.time()
    page = find_page(port, 60, program)
    page.call("Page.navigate", url=f"http://127.0.0.1:{web}/")
    yield page, web, began


def loading(page):
    """How long the page took, by its own clock."""
    return page.evaluate("""(() => {
      const nav = performance.getEntriesByType('navigation')[0];
      const wasm = performance.getEntriesByType('resource').find(entry => /app_bg\\.wasm$/.test(entry.name));
      const paint = performance.getEntriesByName('first-contentful-paint')[0];
      return {loaded: nav && nav.loadEventEnd, wasm_here: wasm && wasm.responseEnd, wasm_bytes: wasm && wasm.decodedBodySize,
        first_words_or_pictures: paint && paint.startTime, browser: navigator.userAgent,
        heap_mb: performance.memory && Math.round(performance.memory.usedJSHeapSize / 1e6)};
    })()""")


def walk(steps, server, measures, began):
    page = steps.page
    with steps.step("start"):
        steps.see("Continue as guest", 90)
        measures["seconds_until_start_page"] = round(time.time() - began, 1)
        measures["first_load"] = loading(page)

    # Now from its first line, with the console kept.
    with steps.step("reload"):
        page.call("Page.enable")
        page.call("Page.addScriptToEvaluateOnNewDocument", source=WATCH)
        page.call("Page.reload")
        time.sleep(1)
        steps.see("Continue as guest", 60)
        measures["second_load"] = loading(page)

    with steps.step("sign-in-form"):
        steps.click("Continue as guest")
        steps.click("Saved servers and other options")
        steps.click("Sign in to a server")
        steps.write("input:not([type=password])", server.base)
        steps.click("Continue")
        steps.until("the password field", lambda: page.evaluate("Boolean(document.querySelector('input[type=password]'))"))
        steps.write("input:not([type=password])", "Alex")
        steps.write("input[type=password]", ui.PASSWORD)

    community = f"document.querySelector('[aria-label*={json.dumps(ui.COMMUNITY)}]')"
    with steps.step("signed-in"):
        steps.click("Sign in", last=True)
        steps.until("the sign-in", lambda: page.evaluate("location.pathname.startsWith('/channels')"), 60)
        steps.until("the community in the list", lambda: page.evaluate(f"Boolean({community})"))

    with steps.step("channel"):
        time.sleep(2)
        steps.try_click("Accept and continue")
        server.say(ui.HELLO)
        page.evaluate(f"{community}.click()")
        time.sleep(1)
        steps.try_click("Accept and continue")
        steps.see(ui.HELLO)

    with steps.step("message-sent"):
        page.evaluate(f"{EDITOR}.focus()")
        page.call("Input.insertText", text=ui.REPLY)
        steps.key("Enter", 13)
        steps.until("the window's message on the server", lambda: server.heard(ui.REPLY))
        steps.see(ui.REPLY)

    with steps.step("typed-with-keys"):
        page.evaluate(f"{EDITOR}.focus()")
        for letter in "keys æøå":
            page.call("Input.dispatchKeyEvent", type="keyDown", key=letter, text=letter)
            page.call("Input.dispatchKeyEvent", type="keyUp", key=letter)
        steps.see("keys æøå", 10)
        steps.key("Enter", 13)
        steps.until("the typed message on the server", lambda: server.heard("keys"))

    with steps.step("switching"):
        steps.until("both channels", lambda: page.evaluate(f"{SWITCH}('planning')"), 20)
        times = [page.evaluate(f"{SWITCH}({json.dumps(name)})") for _ in range(8) for name in ("general", "planning")]
        good = sorted(value for value in times if value is not None)
        measures["channel_switch_ms"] = {"all": [round(value) for value in good], "middle": good and round(good[len(good) // 2])}
        if len(good) < len(times):
            steps.stop(f"{len(times) - len(good)} of {len(times)} switches did not end")

    with steps.step("settings"):
        steps.click("User settings")
        steps.see("Profile customisation")
    for tab in ("Appearance", "Notifications", "Voice & video", "Keybinds", "Encryption", "Network"):
        with steps.step("settings-" + tab.split()[0].lower()):
            steps.click(tab, seconds=10)
            time.sleep(1)

    with steps.step("signed-in-after-reload"):
        page.call("Page.reload")
        time.sleep(1)
        steps.until("the community in the list", lambda: page.evaluate(f"Boolean({community})"), 60)
        measures["signed_in_load"] = loading(page)
        time.sleep(3)  # The present window goes to the newest message a little later.


def call(steps, server):
    """In and out of a voice channel, on a machine without a microphone."""
    with steps.step("call"):
        time.sleep(2)
        steps.click(server.voice)
        steps.until("the call", lambda: steps.has("In voice chat") or (steps.try_click("Skip") and False), 60)
        steps.in_call(server, server.voice, False)
    with steps.step("call-muted"):
        steps.click("Mute microphone")
        steps.in_call(server, server.voice, True)
    with steps.step("call-other-room"):
        steps.click(server.other_voice)
        steps.in_call(server, server.other_voice, True)
    with steps.step("call-deafened"):
        steps.click("Deafen")
        steps.in_call(server, server.other_voice, True, True)
    with steps.step("call-ended"):
        steps.click("Disconnect")
        steps.until("the end of the call", lambda: server.seat() is None and not steps.has("In voice chat"))


def video_server(start, program, folder):
    """LiveKit for this machine; what relay-server must know of it."""
    port, tcp, udp = ui.free_port(), ui.free_port(), ui.free_port()
    secret = secrets.token_hex(32)
    # Not 127.0.0.1 for the pictures: on Windows a socket of the whole machine, as the window's, cannot reach it.
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as own:
        own.connect(("192.0.2.1", 9))  # Nothing is sent.
        address = own.getsockname()[0]
    config = pathlib.Path(folder, "livekit.yaml")
    config.write_text(f"""port: {port}
bind_addresses: ["127.0.0.1"]
rtc:
  tcp_port: {tcp}
  udp_port: {udp}
  use_external_ip: false
  node_ip: {address}
""", encoding="utf-8")
    start("video-server", [str(program), "--config", str(config)], os.environ | {"LIVEKIT_KEYS": f"relay-test: {secret}"})
    return {"RELAY_RTC_API_URL": f"http://127.0.0.1:{port}", "RELAY_RTC_API_KEY": "relay-test", "RELAY_RTC_API_SECRET": secret}


def dragged_while_sharing(steps, server, start, measures):
    """This PC shares a window in a call, and Relay's own window is dragged about meanwhile."""
    window_drag = beside("window-drag", HERE)
    page = steps.page
    with steps.step("share"):
        start("shared-window", [sys.executable, str(RELAY / "test-copy/test-window.py")])
        steps.click(server.voice)
        steps.until("the call", lambda: steps.has("In voice chat") or (steps.try_click("Skip") and False), 60)
        steps.click("Share your screen")
        steps.until("the share picker", lambda: page.evaluate("""Boolean(document.querySelector('[data-flx="relay.share-picker.root"]'))"""))
        steps.try_click("Windows")
        time.sleep(1.5)
        steps.click("Relay testvindue")
        time.sleep(1)
        steps.try_click("Go Live")
        steps.until("the share", lambda: page.evaluate("""Boolean(document.querySelector('[aria-label*="Stop streaming"]')) || document.body.innerText.includes('Stop streaming')"""), 30)
        time.sleep(5)
    if "share" in steps.failed:
        for name in ("video-server.log", "server.log"):
            lines = pathlib.Path(start.out, name).read_text(encoding="utf-8", errors="replace").splitlines()
            print(f"---- {name}", *(line[:400] for line in lines[-25:]), sep="\n")
        return
    with steps.step("dragged-while-sharing"):
        found = measures["dragged_while_sharing"] = window_drag.drag_shown("Relay")
        came = found["window_steps_a_second"] / found["mouse_steps_a_second"]
        if came < 0.5:
            steps.stop(f"the window came along on {came:.0%} of the mouse's steps")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--client", required=True, type=lambda path: pathlib.Path(path).resolve())
    parser.add_argument("--programs", required=True, type=lambda path: pathlib.Path(path).resolve())
    parser.add_argument("--out", required=True)
    parser.add_argument("--browser")
    parser.add_argument("--scale", default="", help="1.25 or 1.5: the page as on a screen with that scaling")
    parser.add_argument("--parts", default="call,hands", help="after the first steps: call, hands (Windows only), drag (Windows only, needs --sfu)")
    parser.add_argument("--sfu", type=lambda path: pathlib.Path(path).resolve(), help="livekit-server, for a call with pictures")
    parser.add_argument("--size", default="1440,900", help="of the browser on Linux; the machine on Windows gives 1024 by 768")
    options = parser.parse_args()
    out = os.path.abspath(options.out)
    os.makedirs(out, exist_ok=True)
    start, measures, failed = Programs(out), {}, ["everything"]
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        try:
            port = ui.free_port()
            server = ui.Server(port)
            video = os.environ | {"RELAY_RTC_URL": f"ws://127.0.0.1:{port}"} | video_server(start, options.sfu, folder) if options.sfu else None
            start("server", [str(options.programs / ("relay-server.exe" if WINDOWS else "relay-server")), "--bind", "127.0.0.1",
                             "--port", str(port), "--udp-port", "0", "--data", os.path.join(folder, "server"),
                             "--name", ui.COMMUNITY], video)
            server.seed()
            alex = server.call("POST", "/api/login", payload={"username": "Alex", "password": ui.PASSWORD})["token"]
            server.call("POST", "/api/channels", alex, {"name": "planning", "kind": "text"})
            planning = next(c["id"] for c in server.call("GET", "/api/bootstrap", alex)["channels"] if c["name"] == "planning")
            for number in range(40):  # So that a switch has something to draw.
                for channel, of in ((server.general, server.mira), (planning, alex)):
                    server.call("POST", "/api/messages", of, {
                        "content": f"Line {number} with **bold**, `code` and a :smile:", "client_id": ui.uuid.uuid4().hex,
                        "channel_id": channel})
            with (on_windows if WINDOWS else on_linux)(start, options, folder) as (page, _, began):
                steps = Steps(page, out)
                try:
                    walk(steps, server, measures, began)
                    if "call" in options.parts:
                        call(steps, server)
                    if "hands" in options.parts and WINDOWS:
                        with steps.step("hands"):
                            __import__("windows_hands").walk(steps, server, folder, EDITOR)
                    if "drag" in options.parts and WINDOWS:
                        dragged_while_sharing(steps, server, start, measures)
                finally:
                    failed = steps.failed
                    with contextlib.suppress(RuntimeError, OSError):
                        lines = page.evaluate("window.__console") or []
                        pathlib.Path(out, "console.txt").write_text("\n".join(lines), encoding="utf-8")
                        print("---- console", *lines[:60], sep="\n")
        except Exception:
            traceback.print_exc()
            failed = failed or ["the script itself"]
        finally:
            start.stop()
            pathlib.Path(out, "measures.json").write_text(json.dumps(measures, indent=1), encoding="utf-8")
            print(json.dumps(measures, indent=1))
    if failed:
        sys.exit("FAILED: " + ", ".join(failed))
    print("everything works")


if __name__ == "__main__":
    main()
