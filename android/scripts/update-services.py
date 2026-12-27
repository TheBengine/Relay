#!/usr/bin/env python3
"""What the update test (try-update.mjs) needs on this machine:

  update-services.py OUT NEWER_APK VERSION FEED_PORT

A signed feed that offers NEWER_APK, and an account service of its own
where noor signs in with one press, and is known the second time as in a real
browser. The service's address and the feed's public files end up in OUT.
"""
import datetime as dt
import functools
import html
import http.server
import importlib.util
import json
import pathlib
import secrets
import shutil
import sys
import urllib.parse

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

out, newer, version = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), sys.argv[3]
feed_port = int(sys.argv[4])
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


class Pages(service.http.RequestHandlerClass):
    def do_GET(self):
        place = urllib.parse.urlsplit(self.path)
        if not place.path.endswith("/auth"):
            return super().do_GET()
        asked = dict(urllib.parse.parse_qsl(place.query))
        code = secrets.token_urlsafe(16)
        service.waiting[code] = (asked, "noor")
        back = asked["redirect_uri"] + "?" + urllib.parse.urlencode({"state": asked["state"], "code": code})
        known = "noor" in self.headers.get("Cookie", "")
        page = f"<!doctype html><meta name=viewport content='width=device-width'><h1><a href='{html.escape(back)}'>Sign in as noor</a></h1>"
        self.send_response(302 if known else 200)
        if known:
            self.send_header("Location", back)
        self.send_header("Set-Cookie", "who=noor; Path=/")
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(page)))
        self.end_headers()
        self.wfile.write(page.encode())


service.http.RequestHandlerClass = Pages
files = functools.partial(http.server.SimpleHTTPRequestHandler, directory=str(site))
feed = http.server.ThreadingHTTPServer(("127.0.0.1", feed_port), files)
(out / "issuer").write_text(service.issuer)
feed.serve_forever()
