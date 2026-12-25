#!/usr/bin/env python3
"""Update from the released Relay 2.0.12 and check that nobody has to sign in.

    scripts/build-web-ui.sh --out web
    cargo build --locked -p relay-server -p relay-client --no-default-features \
        --features relay-client/web-ui-loopback,relay-client/qa-loopback-identity,relay-server/qa-loopback-identity \
        --bin relay-server --bin relay-web
    python3 scripts/test-stay-signed-in.py --client web --bin target/debug --out shots

The logins and settings are written exactly as Relay 2.0.12 leaves them, and
must keep that form here: people update from it. The window then starts with a
browser that has never seen it, while the account service answers that its own
sign-in has ended. It must open Friends and the community without a click, also
at the next start, when the account service answers slowly: 2.0.12 showed the
sign-in screen when it needed half a second. After "Sign out" it must not sign
in by itself.

Standard library, Chrome or Chromium, and openssl. Everything runs on
127.0.0.1 in a temporary folder and is stopped at the end.
"""

import argparse
import base64
import hashlib
import http.server
import importlib.util
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("test_web_ui", HERE / "test-web-ui.py")
ui = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ui)

CLIENT_ID = "relay-desktop"
SUBJECT = "account-of-alex"

# Asks Relay's core something, as the page does.
ASK = """((method, params) => new Promise(done => {
  const id = 1e9 + Math.floor(Math.random() * 1e6), host = window.__relayHost, deliver = host.deliver;
  const end = () => { host.deliver = deliver; };
  host.deliver = message => {
    const answer = typeof message === 'string' ? JSON.parse(message) : message;
    if (answer.id !== id) return deliver.call(host, message);
    end(); done(answer);
  };
  setTimeout(() => { end(); done({error: 'no answer'}); }, 15000);
  window.ipc.postMessage(JSON.stringify({op: 'relay.invoke', id, method, params}));
}))"""


def b64(data):
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


class AccountService:
    """Enough of the account service to sign one person in to Friends once.
    It refuses every saved sign-in, as the real one does when it has ended."""

    def __init__(self, folder):
        self.key = os.path.join(folder, "account-key.pem")
        subprocess.run(["openssl", "genrsa", "-out", self.key, "2048"], check=True, capture_output=True)
        shown = subprocess.run(
            ["openssl", "rsa", "-in", self.key, "-noout", "-modulus"], check=True, capture_output=True, text=True
        )
        modulus = bytes.fromhex(shown.stdout.strip().split("=")[1])
        self.refused = 0
        self.delay = 0  # seconds before every answer
        service = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def answer(self, status, value):
                time.sleep(service.delay)
                body = json.dumps(value).encode()
                self.send_response(status)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def do_GET(self):
                issuer = service.issuer
                if self.path.endswith("/.well-known/openid-configuration"):
                    self.answer(200, {
                        "issuer": issuer,
                        "authorization_endpoint": issuer + "/auth",
                        "token_endpoint": issuer + "/token",
                        "jwks_uri": issuer + "/certs",
                        "response_types_supported": ["code"],
                        "subject_types_supported": ["public"],
                        "id_token_signing_alg_values_supported": ["RS256"],
                    })
                elif self.path.endswith("/certs"):
                    key = {"kty": "RSA", "use": "sig", "alg": "RS256", "kid": "one", "n": b64(modulus), "e": "AQAB"}
                    self.answer(200, {"keys": [key]})
                else:
                    self.answer(404, {})

            def do_POST(self):
                sent = self.rfile.read(int(self.headers.get("Content-Length") or 0)).decode()
                self.answer(*service.token(dict(urllib.parse.parse_qsl(sent))))

            def log_message(self, *_):
                pass

        self.http = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.issuer = f"http://127.0.0.1:{self.http.server_port}/realms/relay-accounts"
        threading.Thread(target=self.http.serve_forever, daemon=True).start()

    def token(self, asked):
        self.refused += 1
        return 400, {"error": "invalid_grant"}

    def identity(self, nonce, subject=SUBJECT, name="alex"):
        now = int(time.time())
        head = {"alg": "RS256", "typ": "JWT", "kid": "one"}
        claims = {
            "iss": self.issuer, "aud": CLIENT_ID, "sub": subject, "preferred_username": name,
            "iat": now, "exp": now + 300, "auth_time": now, "nonce": nonce,
        }
        signed = f"{b64(json.dumps(head).encode())}.{b64(json.dumps(claims).encode())}"
        signature = subprocess.run(
            ["openssl", "dgst", "-sha256", "-sign", self.key], input=signed.encode(), check=True, capture_output=True
        ).stdout
        return f"{signed}.{b64(signature)}"


class Profile:
    """The files of one Windows user, as Relay 2.0.12 leaves them. The folder
    `vault` stands in for Windows' credential store (`dev_vault.rs`)."""

    def __init__(self, folder):
        self.folder = pathlib.Path(folder)
        for name in ("config", "crypto", "vault"):
            (self.folder / name).mkdir(parents=True)

    def credential(self, target, value):
        name = hashlib.sha256(target.encode()).hexdigest()
        (self.folder / "vault" / name).write_text(json.dumps(value), encoding="utf-8")

    def login(self, url, token):
        boot = ui.Server(int(url.rsplit(":", 1)[1])).call("GET", "/api/bootstrap", token)
        user, pin = boot["user"], boot.get("host_authority")
        stored = {
            "version": 2 if pin else 1,
            "url": url,
            "server_id": boot["server_id"],
            "session": {"token": token, "user": {
                "id": user["id"], "username": user["username"], "role": user["role"],
                "profile": {
                    "effect_settings": {"speed": 100, "amount": 100},
                    "appearance": {"pronouns": "", "accent": 5793266, "banner": 2303016},
                    "display_name": "", "bio": "", "avatar_url": None, "version": 0,
                },
            }},
        }
        if pin:
            stored["authority"] = {"pin": pin, "account_provider": boot.get("account_provider"), "previous_urls": []}
        self.credential("Relay/session/" + url, stored)
        return {
            "last_target": None, "name": boot["server_name"], "server_id": boot["server_id"],
            "url": url, "username": user["username"],
        }

    def account(self, issuer):
        binding = hashlib.sha256(f"{issuer}\0{CLIENT_ID}".encode()).hexdigest()
        self.credential("Relay/central-account-v1/" + binding, {
            "issuer": issuer, "client_id": CLIENT_ID, "subject": SUBJECT, "nonce": "nonce-of-the-old-sign-in",
            "refresh_token": "grant-that-has-ended", "short_lived": True,
        })

    def preferences(self, issuer, communities):
        value = {"last_relay_identity": [issuer, SUBJECT]}
        if communities:
            value.update(communities=communities, server=communities[0]["url"])
        (self.folder / "config" / "preferences.json").write_text("RLYPREF1" + json.dumps(value), encoding="utf-8")
        (self.folder / "config" / "web-page-token").write_text("0123456789abcdef0123456789abcdef")


class Run:
    def __init__(self, options, folder, out):
        self.folder, self.out = folder, out
        self.client = os.path.abspath(options.client)
        self.binaries = pathlib.Path(options.bin).resolve()
        self.browser = ui.browser_path(options.browser)
        self.started = []

    def start(self, name, command, env=None):
        with open(os.path.join(self.out, name + ".log"), "a", encoding="utf-8") as log:
            process = subprocess.Popen(command, stdout=log, stderr=subprocess.STDOUT, env={**os.environ, **(env or {})})
        self.started.append(process)
        return process

    @staticmethod
    def end(process):
        process.terminate()
        try:
            process.wait(20)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()

    def server(self, name, env=None, *extra):
        port = ui.free_port()
        command = [str(self.binaries / "relay-server"), "--bind", "127.0.0.1", "--port", str(port), "--udp-port", "0"]
        command += ["--data", f"{self.folder}/{name}", "--name", name, *extra]
        self.start(name.lower().replace(" ", "-"), command, {k: v.replace("PORT", str(port)) for k, v in (env or {}).items()})
        server = ui.Server(port)
        for _ in range(150):
            try:
                server.call("GET", "/health")
                return server
            except (OSError, RuntimeError):
                time.sleep(0.2)
        sys.exit(f"{name} did not start; see the logs in {self.out}")

    def window(self, profile, port, env):
        own = {"HOME": str(profile.folder), "RELAY_CONFIG_DIR": f"{profile.folder}/config"}
        own.update(RELAY_CRYPTO_DIR=f"{profile.folder}/crypto", RELAY_DEV_VAULT=f"{profile.folder}/vault")
        command = [str(self.binaries / "relay-web"), "--client", self.client, "--loopback", str(port)]
        process = self.start("window", command, {**env, **own})
        for _ in range(120):
            try:
                urllib.request.urlopen(f"http://127.0.0.1:{port}/", timeout=5).close()
                return process
            except OSError:
                time.sleep(0.5)
        sys.exit(f"the window did not start; see the logs in {self.out}")

    def page(self, name):
        """A browser that has never seen Relay."""
        devtools = ui.free_port()
        command = [self.browser, "--headless=new", "--no-sandbox", "--disable-gpu", "--no-first-run", "--lang=en-GB"]
        command += ["--window-size=1440,900", f"--user-data-dir={self.folder}/browser-{name}"]
        command += [f"--remote-debugging-port={devtools}", "about:blank"]
        self.start("browser", command)
        for _ in range(120):
            try:
                listed = json.load(urllib.request.urlopen(f"http://127.0.0.1:{devtools}/json", timeout=5))
                entry = next(entry for entry in listed if entry.get("type") == "page")
                page = ui.proof.Page(entry["webSocketDebuggerUrl"])
                page.call("Page.enable")
                page.call("Page.addScriptToEvaluateOnNewDocument", source=ui.WATCH)
                return page
            except (OSError, StopIteration):
                time.sleep(0.5)
        sys.exit(f"the browser did not start; see the logs in {self.out}")


def signed_in(steps, address, urls, name):
    """Opens the page and waits, without touching anything."""
    page = steps.page
    page.call("Page.navigate", url=address)
    steps.until("the window opening by itself", lambda: page.evaluate("location.pathname.startsWith('/channels')"))

    def connected():
        answer = page.evaluate(f"window.__relayHost ? {ASK}('communities.list', {{}}) : {{error: 'starting'}}")
        if not answer.get("ok"):
            print("waiting:", answer.get("error"), flush=True)
            return False
        listed = answer["value"]["communities"]
        return {entry["url"] for entry in listed if entry["connected"]} >= set(urls)

    steps.until("a connection to every saved login", connected)

    # A page which signs in by itself passes its sign-in address for a moment.
    # It must not stay there, and not come back to it.
    def not_asked():
        return page.evaluate("location.pathname.startsWith('/channels')") and not steps.has("Sign in again")

    def stays_open():
        if not not_asked():
            return False
        time.sleep(1)
        return not_asked()

    steps.until("the window staying open without asking for a sign-in", stays_open, 15)
    steps.done(name)


def check(run, service):
    where = {"RELAY_ACCOUNT_ISSUER": service.issuer, "RELAY_ACCOUNT_COMMUNITY_URL": "http://127.0.0.1:PORT"}
    friends = run.server("Friends", where, "--people")
    house = run.server(ui.COMMUNITY)
    env = {"RELAY_ACCOUNT_ISSUER": service.issuer, "RELAY_PEOPLE_URL": friends.base}

    asked = friends.call("POST", "/api/account-login/challenge", payload={"destination": friends.base, "register": True})
    proof = {"challenge_id": asked["challenge_id"], "id_token": service.identity(asked["nonce"])}
    friend = friends.call("POST", "/api/account-login", payload=proof)["token"]
    member = house.call("POST", "/api/register", payload={"username": "Alex", "password": ui.PASSWORD})["token"]

    for name, servers in (("friends-only", []), ("friends-and-community", [house])):
        profile = Profile(f"{run.folder}/{name}")
        profile.login(friends.base, friend)
        profile.account(service.issuer)
        profile.preferences(service.issuer, [profile.login(server.base, member) for server in servers])
        urls = [friends.base] + [server.base for server in servers]
        port = ui.free_port()
        address = f"http://127.0.0.1:{port}/"

        refused = service.refused
        window = run.window(profile, port, env)
        steps = ui.Walk(run.page(name), run.out)
        signed_in(steps, address, urls, name + "-after-the-update")
        steps.until("the account service refusing the old sign-in", lambda: service.refused > refused)
        time.sleep(3)
        signed_in(steps, address, urls, name + "-account-ended")
        run.end(window)

        # The account is saved again, but its service is slow to answer.
        profile.account(service.issuer)
        refused, service.delay = service.refused, 2
        window = run.window(profile, port, env)
        signed_in(steps, address, urls, name + "-slow-account-service")
        steps.until("the slow account service answering", lambda: service.refused > refused)
        service.delay = 0
        time.sleep(3)
        signed_in(steps, address, urls, name + "-next-start")

    # The last profile still has two logins. Signing out is respected.
    steps.click("User settings")
    steps.click("Sign out")
    time.sleep(1)
    steps.click("Sign out", last=True)
    steps.see("Sign in to a server")
    run.end(window)
    run.window(profile, port, env)
    steps.page.call("Page.navigate", url=address)
    steps.see("Sign in to a server", 60)
    time.sleep(8)
    if not steps.has("Sign in to a server"):
        steps.stop("the window signed in by itself after signing out")
    steps.done("signed-out")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--client", required=True, help="folder or web.zip from build-web-ui.sh")
    parser.add_argument("--bin", required=True, help="folder with relay-server and relay-web")
    parser.add_argument("--out", required=True, help="folder for pictures and logs")
    parser.add_argument("--browser")
    options = parser.parse_args()
    out = os.path.abspath(options.out)
    os.makedirs(out, exist_ok=True)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        run = Run(options, folder, out)
        try:
            check(run, AccountService(folder))
            print("everyone stays signed in")
        finally:
            for process in reversed(run.started):
                if process.poll() is None:
                    run.end(process)


if __name__ == "__main__":
    main()
