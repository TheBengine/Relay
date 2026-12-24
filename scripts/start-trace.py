"""Trial only: starts relay.exe with an empty profile and prints where the time of a start goes."""
import json, os, pathlib, statistics, subprocess, sys, tempfile, time

program, times = pathlib.Path(sys.argv[1]).resolve(), int(sys.argv[2])


def start(folder, name):
    profile = pathlib.Path(folder) / "profile"
    for part in ("config", "encryption", "server-data"):
        (profile / part).mkdir(parents=True, exist_ok=True)
    prefs = profile / "config/preferences.json"
    if not prefs.exists():
        prefs.write_text(json.dumps({"username": "test", "close_to_tray": False, "audio": {
            "sounds_enabled": False, "input_device": "none", "output_device": "none"}}))
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith("RELAY_")} | {
        "RELAY_PROFILE_DIR": str(profile), "RELAY_CONFIG_DIR": str(profile / "config"),
        "RELAY_CRYPTO_DIR": str(profile / "encryption"), "RELAY_SERVER_DATA_DIR": str(profile / "server-data")}
    began = time.time() * 1000
    running = subprocess.Popen([str(program)], env=env)
    time.sleep(10)
    subprocess.run(["taskkill", "/T", "/F", "/PID", str(running.pid)], capture_output=True)
    running.wait()
    print(f"== {name}")
    trace = next(profile.rglob("trace.txt"), None)
    if not trace:
        print("no trace", [p.read_text(errors="replace")[-1500:] for p in profile.rglob("relay.log")])
        sys.exit(1)
    at = {}
    for line in trace.read_text(encoding="utf-8").splitlines():
        when, what = line.split(" ", 1)
        at.setdefault("opened" if what.startswith("open webview took") else what, int(when) - began)
    print({k: round(v) for k, v in at.items() if k in ("opened", "asked /", "page script begins")}, flush=True)
    time.sleep(1)
    return at["asked /"] - at["opened"] if "asked /" in at and "opened" in at else None


import winreg
WHERE = r"SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments"
out = pathlib.Path(sys.argv[3]).resolve()
VARIANTS = {
    "as it is": "",
    "no SmartScreen": "--disable-features=msSmartScreenProtection",
    "no proxy": "--no-proxy-server",
    "no background network": "--disable-background-networking --disable-component-update --disable-sync --disable-domain-reliability",
    "no default apps": "--no-first-run --disable-default-apps --disable-extensions",
    "all": "--disable-features=msSmartScreenProtection --no-proxy-server --disable-background-networking --disable-component-update --disable-sync --no-first-run --disable-default-apps --disable-extensions",
}
found = {}
with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
    start(folder, "warming up")
for number in range(times):
    for name, arguments in VARIANTS.items():
        with winreg.CreateKeyEx(winreg.HKEY_LOCAL_MACHINE, WHERE, 0, winreg.KEY_ALL_ACCESS) as key:
            winreg.SetValueEx(key, "relay.exe", 0, winreg.REG_SZ, "--lang=en-GB " + arguments)
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
            took = start(folder, f"{name} {number}")
            if took is not None:
                found.setdefault(name, []).append(took)
with winreg.CreateKeyEx(winreg.HKEY_LOCAL_MACHINE, WHERE, 0, winreg.KEY_ALL_ACCESS) as key:
    winreg.SetValueEx(key, "relay.exe", 0, winreg.REG_SZ, f"--lang=en-GB --log-net-log={out}\\net.json --trace-startup=*,disabled-by-default-network --trace-startup-file={out}\\trace.json --trace-startup-duration=5 --trace-startup-format=json")
with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
    start(folder, "with a trace")
print("SUMMARY opened to asked, ms")
for name, values in found.items():
    print(f"SUMMARY {name}: middle {statistics.median(values):.0f} of {[round(v) for v in values]}")
