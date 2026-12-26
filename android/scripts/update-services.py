#!/usr/bin/env python3
"""What the update test (try-update.mjs) needs on this machine:

  update-services.py OUT NEWER_APK VERSION FEED_PORT CONTROL_PORT

An account service of its own, a signed feed that offers NEWER_APK, and
/visit?name=…&page=… for "NAME signs in on that page in the browser". The
account service's address and the feed's public files end up in OUT.
"""
import datetime as dt
import functools
import http.server
import importlib.util
import json
import pathlib
import shutil
import sys
import threading
import urllib.parse

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

out, newer, version = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), sys.argv[3]
feed_port, control_port = map(int, sys.argv[4:6])
scripts = pathlib.Path(__file__).resolve().parents[2] / "scripts"
sys.path.insert(0, str(scripts))


def tool(name):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), scripts / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


publisher, accounts = tool("publish-updates"), tool("test-accounts-and-servers")
out.mkdir(parents=True)

now = dt.datetime.now(dt.timezone.utc)
online = {role: Ed25519PrivateKey.generate() for role in publisher.ROLES}
root = publisher.root_metadata([Ed25519PrivateKey.generate(), Ed25519PrivateKey.generate()], online, now)
raw = newer.read_bytes()
sequence = now.strftime("%Y%m%d%H%M%S")
release = {
    "schema": 1, "app_id": publisher.APP_ID, "platform": publisher.platform("android"), "channel": "android",
    "version": version, "sequence": sequence, "installer_target": publisher.target("android", version, sequence),
    "installer_sha256": publisher.digest(raw), "installer_bytes": len(raw),
    "notes": "Only for the test.", "handoff": None,
}
publisher.validate_release(release, None)
release_bytes, metadata = publisher.prepare_metadata(publisher.decode(root)["signed"], online, release, 1, now)
site = out / "site"
for name, data in {
    "metadata/root.json": root, "metadata/1.root.json": root,
    **{f"metadata/{name}": data for name, data in metadata.items()},
    "targets/android-arm64/android/release.json": release_bytes,
}.items():
    (site / name).parent.mkdir(parents=True, exist_ok=True)
    (site / name).write_bytes(data)
shutil.copyfile(newer, site / "targets" / release["installer_target"])
here = f"http://127.0.0.1:{feed_port}"
(out / "root.json").write_bytes(root)
(out / "policy.json").write_text(json.dumps({
    "schema": 1, "mode": "signed", "channel": "android", "metadata": f"{here}/metadata/", "targets": f"{here}/targets/",
    "root_sha256": publisher.digest(root),
}))

service = accounts.AccountService(str(out))


class Control(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        asked = dict(urllib.parse.parse_qsl(urllib.parse.urlsplit(self.path).query))
        try:
            service.visit(asked["page"], asked["name"])
            status = 200
        except Exception as error:
            print("the visit failed:", error, flush=True)
            status = 500
        self.send_response(status)
        self.send_header("Content-Length", "0")
        self.end_headers()


files = functools.partial(http.server.SimpleHTTPRequestHandler, directory=str(site))
feed = http.server.ThreadingHTTPServer(("127.0.0.1", feed_port), files)
threading.Thread(target=feed.serve_forever, daemon=True).start()
control = http.server.ThreadingHTTPServer(("127.0.0.1", control_port), Control)
(out / "issuer").write_text(service.issuer)
control.serve_forever()
