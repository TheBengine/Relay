"""Trial only: starts relay.exe with an empty profile and prints where the time of a start goes."""
import json, os, pathlib, shutil, statistics, subprocess, sys, tempfile, time

program = pathlib.Path(sys.argv[1]).resolve() / "relay.exe"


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
    lines = [line.split(" ", 1) for line in trace.read_text(encoding="utf-8").splitlines()]
    asked = [int(at) - began for at, what in lines if what.startswith(("asked / ", "asked /channels")) or what == "asked /"]
    begins = [int(at) - began for at, what in lines if what == "page script begins"]
    trace.unlink()
    time.sleep(1)
    print([round(v) for v in asked], [round(v) for v in begins], flush=True)
    return (begins[-1], begins[-1] - asked[0], len(begins)) if begins and asked else None


found = {}
for number in range(int(sys.argv[4]) + 1):
    for name, source in (("before", sys.argv[2]), ("after", sys.argv[3]))[::1 if number % 2 else -1]:
        shutil.copy2(source, program)
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
            for kind in ("first start", "later start"):
                took = start(folder, f"{name}, {kind}, {number}")
                if number and took:
                    found.setdefault(f"{kind}, {name}", []).append(took)
for name, values in sorted(found.items()):
    print(f"SUMMARY {name}: the page that stays begins {statistics.median(v[0] for v in values):.0f} ms after the start,"
          f" {statistics.median(v[1] for v in values):.0f} ms after the first request; loads {sorted({v[2] for v in values})}; {len(values)} starts")
