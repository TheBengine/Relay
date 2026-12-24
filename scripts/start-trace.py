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
    for line in trace.read_text(encoding="utf-8").splitlines()[:110]:
        at, what = line.split(" ", 1)
        print(f"{int(at) - began:7.0f}  {what[:110]}")
    time.sleep(2)


for number in range(times):
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        start(folder, f"first start {number + 1}")
        if number < 2:
            start(folder, f"second start {number + 1}")
