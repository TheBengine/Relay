#!/usr/bin/env python3
"""Notifications while Relay is away, on the phone try.sh signed in: away.py APP OUT

Mira writes on the server; what the phone shows is read from Android itself.
"""
import importlib.util, json, pathlib, re, subprocess, sys, time, urllib.request
import xml.etree.ElementTree as tree

app, out = sys.argv[1], pathlib.Path(sys.argv[2])
sys.argv = ["test-web-ui.py"]
place = pathlib.Path(__file__).resolve().parents[2] / "scripts/test-web-ui.py"
spec = importlib.util.spec_from_file_location("web_ui", place)
web_ui = importlib.util.module_from_spec(spec)
spec.loader.exec_module(web_ui)
server = web_ui.Server(4700)
count = 20
failed = []


def adb(*words, check=True):
    return subprocess.run(["adb", *words], check=check, capture_output=True, timeout=60).stdout


def shell(words, check=False):
    return adb("shell", words, check=check).decode(errors="replace").replace("\r", "")


def picture(name):
    global count
    count += 1
    (out / f"{count}-{name}.png").write_bytes(adb("exec-out", "screencap", "-p"))


def wrong(what):
    """The rest is tried too: a round on GitHub takes long."""
    failed.append(what)
    print(f"FAILED: {what}", flush=True)


def until(what, look, seconds=30):
    began = time.monotonic()
    while time.monotonic() - began < seconds:
        found = look()
        if found:
            print(f"ok    {what} ({time.monotonic() - began:.1f} s)", flush=True)
            return found
        time.sleep(0.3)
    picture("stopped")
    print(shown(), flush=True)
    wrong(what)


def shown():
    """The message notifications of Relay: name and everything they say."""
    text = shell("dumpsys notification --noredact")
    text = text.split("Notification List:", 1)[-1].split("\n  \n", 1)[0]
    found = {}
    for one in re.split(r"\n    NotificationRecord\(", text)[1:]:
        name = re.search(r"tag=(\S+)", one.split("\n", 1)[0])
        if f"pkg={app}" in one and name and name.group(1) not in ("null", "ranker_group"):  # the second is Android's own
            found[name.group(1)] = one
    return found


def says(text):
    return lambda: next((name for name, said in shown().items() if text in said), None)


def person(name):
    return server.call("POST", "/api/login", payload={"username": name, "password": web_ui.PASSWORD})


def say(text, channel=None, to=None, mention=True):
    message = {"content": text, "client_id": web_ui.uuid.uuid4().hex}
    message |= {"recipient_id": to} if to else {"channel_id": channel}
    if mention:
        message["mentions"] = [alex["user"]["id"]]
    server.call("POST", "/api/messages", mira["token"], message)


def home():
    shell("input keyevent HOME")
    time.sleep(1.5)


def on_screen(text):
    shell("uiautomator dump /sdcard/screen.xml")
    try:
        nodes = tree.fromstring(shell("cat /sdcard/screen.xml")).iter("node")
    except tree.ParseError:
        return None
    for node in nodes:
        if re.search(text, node.get("text") or ""):
            left, top, right, bottom = map(int, re.findall(r"\d+", node.get("bounds")))
            return (left + right) // 2, (top + bottom) // 2
    return None


def tap(text):
    place = until(f"“{text}” is on the screen", lambda: on_screen(text))
    if place:
        shell("input tap %d %d" % place)


def process():
    return shell(f"pidof {app}").strip()


def page():
    adb("forward", "tcp:4712", f"localabstract:webview_devtools_remote_{process()}", check=False)
    try:
        pages = json.load(urllib.request.urlopen("http://127.0.0.1:4712/json", timeout=5))
        return next((one["url"] for one in pages if one["type"] == "page"), "")
    except OSError:
        return ""


def open_from_shade(name, text):
    shell("cmd statusbar expand-notifications")
    time.sleep(1.5)
    picture(f"{name}-shade")
    tap(text)


def turn(to):
    subprocess.run(["node", str(pathlib.Path(__file__).with_name("switch.mjs")), app, to], check=True, timeout=60)


def kept():
    return shell(f"run-as {app} sh -c 'cat $(find files -name phone-notifications.json)'")


def processor():
    """Seconds of processor time Relay and its helper have used."""
    ticks = shell(f"for p in $(pidof {app}) $(pidof librelay_iroh.so); do cat /proc/$p/stat; done")
    return sum(sum(map(int, line.rsplit(")", 1)[1].split()[11:13])) for line in ticks.splitlines() if ")" in line) / 100


mira, alex = person("Mira"), person("Alex")
boot = server.call("GET", "/api/bootstrap", mira["token"])
general = next(c["id"] for c in boot["channels"] if c["name"] == "general")
plans = server.call("POST", "/api/channels", alex["token"], {"name": "plans", "kind": "text"})["id"]

# Android's question whether Relay may work in the background, at the second visit.
until("Android asks about the battery", lambda: "RequestIgnoreBatteryOptimizations" in shell("dumpsys activity activities"))
time.sleep(1)
picture("battery-question")
tap("(?i)^allow$")
until("the answer is kept", lambda: app in shell("dumpsys deviceidle whitelist"))

home()
say("Nothing for you here", plans, mention=False)
say("Can you come **tonight**?", plans)
name = until("a mention is told while Relay is away", says("Can you come tonight?"))
if says("Nothing for you here")():
    wrong("a message without a mention is not told")
say("Or tomorrow?", plans)
until("the next one joins it", says("Or tomorrow?"))
if len(shown()) != 1 or not says("Can you come tonight?")():
    wrong(f"one notification holds both: {list(shown())}")
open_from_shade("mention", "tomorrow")  # the newest shows, folded or not
until("a tap opens that chat", lambda: f"/{name}" in page())
until("the notification is gone", lambda: not shown())
time.sleep(3)
picture("opened-from-notification")

turn("off")
home()
until("the core hears of the switch", lambda: '"on":false' in kept())
say("Not now", general)
time.sleep(4)
if shown():
    wrong("nothing is told while notifications are off")
shell(f"am start -W -n {app}/io.github.thebengine.relay.MainActivity")
turn("on")

home()
until("and that it is on again", lambda: '"on":true' in kept())
say("Read me somewhere else", general)
until("another chat is told", says("Read me somewhere else"))
sequence = max(m["sequence"] for m in server.call("GET", f"/api/messages?channel_id={general}", alex["token"]))
server.call("PATCH", "/api/read-state", alex["token"], {"channel_id": general, "peer_id": None, "last_read_sequence": sequence})
until("reading it on another device takes it away", lambda: not shown(), 90)

before = processor()
time.sleep(30)
print(f"at rest Relay used {(processor() - before) / 30 * 100:.2f} % of one processor", flush=True)

# Another network, as when leaving home.
shell("cmd connectivity airplane-mode enable")
time.sleep(4)
shell("cmd connectivity airplane-mode disable")
until("the phone has a network again", lambda: "CONNECTED" in shell("dumpsys connectivity | grep -m1 'Active default network: [0-9]' && echo CONNECTED"), 60)
say("After the tunnel", general)
until("messages come after a change of network", says("After the tunnel"))

# The phone sleeps.
shell("input keyevent SLEEP")
shell("dumpsys battery unplug; dumpsys deviceidle force-idle deep")
time.sleep(2)
say("In the night", general)
until("messages come while the phone sleeps", says("In the night"))
shell("dumpsys deviceidle unforce; dumpsys battery reset; input keyevent WAKEUP; wm dismiss-keyguard")

# Android ends the process, as when memory is short.
old = process()
shell(f"run-as {app} kill -9 {old}")
say("While Relay was gone", plans)
until("Android starts Relay again", lambda: process() not in ("", old), 60)
until("what came meanwhile is told", says("While Relay was gone"), 60)
open_from_shade("restarted", "While Relay was gone")
until("a tap opens that chat in the new process", lambda: f"/{name}" in page(), 60)
# Until the page is up it shows what was there before.
until("the message is in that chat", lambda: on_screen("While Relay was gone"), 60)
picture("opened-after-restart")

# The phone was started: nobody has opened Relay yet.
home()
shell(f"am force-stop {app}")
adb("root", check=False)
time.sleep(3)
adb("wait-for-device")
adb("reverse", "tcp:4700", "tcp:4700")
shell(f"am broadcast -a android.intent.action.BOOT_COMPLETED -f 0x20 -p {app}")
until("Relay starts with the phone", process, 30)
time.sleep(5)
say("Good morning", general)
until("and tells messages before anybody opened it", says("Good morning"), 60)
picture("after-start-of-the-phone")
if failed:
    raise SystemExit("FAILED:\n" + "\n".join(failed))
