#!/usr/bin/env python3
"""A friend joins a real server through iroh, in the real interface.

    scripts/build-web-ui.sh --out web
    cargo build --locked -p relay-server -p relay-client --no-default-features \
        --features relay-client/web-ui-loopback --bin relay-server --bin relay-web
    cargo build --locked --manifest-path iroh-helper/Cargo.toml --target-dir target
    xvfb-run -a python3 scripts/test-iroh-join.py --client web --bin target/debug --out shots

The server is started as Relay starts it on a host's PC and shared by the
host's relay-iroh; the friend's window runs its own. Both use iroh's loopback
mode, so nothing leaves this machine. It fails when

- an invitation without any iroh route or direct address, made for Tailscale,
  no longer opens the Tailscale step;
- a dead iroh route has no way on: the invitation's direct address by itself,
  Tailscale when the person asks for it;
- the friend cannot join with the invitation alone, read, write and call;
- the window does not say that the connection is a direct one;
- the friend is lost after the host stopped and started the server again, and
  the friend's Relay was closed meanwhile.
"""

import argparse
import importlib.util
import json
import os
import pathlib
import secrets
import subprocess
import sys
import tempfile
import time
import urllib.parse
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("test_web_ui", HERE / "test-web-ui.py")
ui = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ui)

AGAIN = "The server is back."
AGAIN_REPLY = "And so is the friend."
TAILNET = "http://100.70.1.2:4580"


def invitation(server, server_id, code, iroh=None, alternatives=()):
    """As `Invitation::link` writes it."""
    query = {"v": "4" if iroh or alternatives else "1", "server": server, "server_id": server_id}
    fragment = {"invite": code}
    if alternatives:
        query["alt"] = " ".join(alternatives)
    if iroh:
        query["iroh"] = iroh["endpoint_id"]
        fragment["it"] = iroh["token"]
    return f"relay://join?{urllib.parse.urlencode(query)}#{urllib.parse.urlencode(fragment)}"


def iroh_address(route):
    return f"http://{route['endpoint_id']}.iroh:4580"


class Host:
    """The host's PC: its server on fixed ports, and the helper that shares it."""

    def __init__(self, start, binaries, folder):
        self.start, self.binaries, self.data = start, binaries, pathlib.Path(folder) / "server"
        self.port, self.peer, self.voice = ui.free_port(), ui.free_port(), ui.free_port()
        self.secret = secrets.token_hex(24)
        env = {**os.environ, "RELAY_IROH_CONTROL_TOKEN": self.secret, "RELAY_IROH_NETWORK": "loopback"}
        helper = subprocess.Popen(
            [str(binaries / "relay-iroh"), "--state-dir", f"{folder}/host-iroh"],
            env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, start_new_session=True,
        )
        start.started.append(("helper", helper))
        self.control = json.loads(helper.stdout.readline())["control_url"]
        self.process = None
        # A server is shared only once it has an owner.
        subprocess.run(
            [str(binaries / "relay-server"), "--data", str(self.data), "--init-admin", "Alex"],
            env={**os.environ, "RELAY_ADMIN_PASSWORD": ui.PASSWORD}, check=True, capture_output=True,
        )

    def helper(self, path, body):
        headers = {"Content-Type": "application/json", "Authorization": "Bearer " + self.secret}
        request = urllib.request.Request(self.control + path, json.dumps(body).encode(), headers)
        with urllib.request.urlopen(request, timeout=30) as reply:
            return json.loads(reply.read() or b"null")

    def open(self):
        self.process = self.start(
            "server",
            [str(self.binaries / "relay-server"), "--bind", "127.0.0.1", "--port", str(self.port)]
            + ["--udp-port", str(self.voice), "--network-peer-port", str(self.peer)]
            + ["--data", str(self.data), "--name", ui.COMMUNITY],
        )

    def share(self):
        runtime = json.loads((self.data / "server-runtime.json").read_text())
        ingress = runtime["network_ingress_token"]
        return self.helper("/host", {"peer_port": self.peer, "ingress_token": ingress, "udp_port": self.voice})

    def close(self):
        self.helper("/unhost", {})
        self.process.terminate()
        self.process.wait(20)


def paste(steps, link):
    steps.click("Join with an invitation")
    steps.write("input, [role=dialog] textarea", link)
    steps.click("Join server")


def close(steps):
    steps.key("Escape", 27)
    steps.until("the dialog to close", lambda: not steps.page.evaluate("Boolean(document.querySelector('[role=dialog]'))"))


def walk(page, host, server, route, server_id, address, out):
    steps = ui.Walk(page, out)
    page.call("Page.enable")
    page.call("Page.addScriptToEvaluateOnNewDocument", source=ui.WATCH)
    page.call("Page.navigate", url=address)
    steps.see("Continue as guest", 60)
    steps.click("Continue as guest")
    dead = {"endpoint_id": "b" * 64, "token": "B" * 43}

    # Older invitations: nobody has to change a setting to use one.
    paste(steps, invitation(TAILNET, server_id, "old-code"))
    steps.see("This invitation uses Tailscale")
    steps.done("tailscale-invitation")
    close(steps)

    # Tailscale is offered when iroh fails, never started by itself.
    paste(steps, invitation(TAILNET, server_id, "both-code", dead))
    steps.see("Use Tailscale instead", 90)
    steps.done("iroh-away")
    steps.click("Use Tailscale instead")
    steps.see("This invitation uses Tailscale")
    close(steps)

    # A direct address in the same invitation takes over without a question.
    direct = f"http://127.0.0.1:{host.port}"
    paste(steps, invitation(direct, server_id, server.invite(), dead))
    steps.see(f"Join {ui.COMMUNITY}", 90)
    steps.done("direct-instead")
    close(steps)

    # The standard way: nothing but the invitation.
    paste(steps, invitation(iroh_address(route), server_id, server.invite(), route))
    steps.see(f"Join {ui.COMMUNITY}", 60)
    steps.done("invitation")
    steps.write("input:not([type=password])", "Noor")
    steps.click("Join", last=True)
    in_app = lambda: page.evaluate("location.pathname.startsWith('/channels')")
    steps.until("the join", in_app, 60)
    listed = f"[aria-label*={json.dumps(ui.COMMUNITY)}]"
    steps.until("the community in the list", lambda: page.evaluate(f"Boolean(document.querySelector('{listed}'))"))
    time.sleep(2)
    steps.try_click("Accept and continue")
    server.say(ui.HELLO)
    page.evaluate(f"document.querySelector('{listed}').click()")
    steps.see(ui.HELLO)
    # The sign above the person's name says how the server is reached.
    steps.see("Direct connection")
    say(steps, server, ui.REPLY)
    steps.done("message-through-iroh")

    steps.click(server.voice)
    steps.until("the call", lambda: steps.has("In voice chat") or (steps.try_click("Skip") and False), 60)
    time.sleep(2)
    steps.see("Voice · direct", 30)
    steps.done("call-through-iroh")
    steps.click("Disconnect")
    steps.until("the end of the call", lambda: not steps.has("In voice chat"))


def return_after_restart(page, server, address, out):
    steps = ui.Walk(page, out, count=6)
    page.call("Page.enable")
    page.call("Page.addScriptToEvaluateOnNewDocument", source=ui.WATCH)
    page.call("Page.navigate", url=address)
    listed = f"[aria-label*={json.dumps(ui.COMMUNITY)}]"
    steps.until("the community in the list", lambda: page.evaluate(f"Boolean(document.querySelector('{listed}'))"), 60)
    server.say(AGAIN)
    page.evaluate(f"document.querySelector('{listed}').click()")
    steps.click("general")
    steps.see(AGAIN, 60)
    say(steps, server, AGAIN_REPLY)
    steps.done("back-after-restart")


def say(steps, server, text):
    steps.page.evaluate("document.querySelector('[contenteditable=true][role=textbox]').focus()")
    steps.page.call("Input.insertText", text=text)
    steps.key("Enter", 13)
    steps.until("the friend's message on the server", lambda: server.heard(text), 60)


class Server(ui.Server):
    def owner(self):
        self.alex = self.call("POST", "/api/login", payload={"username": "Alex", "password": ui.PASSWORD})["token"]
        return self.alex

    def invite(self):
        return self.call("POST", "/api/invites", self.alex)["code"]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--client", required=True, help="folder or web.zip from build-web-ui.sh")
    parser.add_argument("--bin", required=True, help="folder with relay-server, relay-web and a debug relay-iroh")
    parser.add_argument("--out", required=True, help="folder for pictures and logs")
    parser.add_argument("--browser")
    options = parser.parse_args()
    out = os.path.abspath(options.out)
    os.makedirs(out, exist_ok=True)
    binaries = pathlib.Path(options.bin).resolve()
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder, ui.Programs(out) as start:
        host = Host(start, binaries, folder)
        host.open()
        server = Server(host.port)
        server.seed()
        server_id = server.call("GET", "/api/health")["server_id"]
        route = host.share()
        env = {"RELAY_IROH_HELPER": str(binaries / "relay-iroh"), "RELAY_DEV_VAULT": f"{folder}/vault"}

        web = ui.free_port()

        def window():
            # Without iroh's directory the friend is told where the host listens.
            told = {**env, "RELAY_IROH_DIRECT": ",".join(route["direct"])}
            return ui.window(start, binaries, options, folder, told, web)

        page, address = window()
        walk(page, host, server, route, server_id, address, out)

        # The host stops the server and starts it again, as in Hosting.
        start.stop("browser", "window")
        host.close()
        host.open()
        server.wait()
        before, route = route, host.share()
        if (before["endpoint_id"], before["token"]) != (route["endpoint_id"], route["token"]):
            sys.exit("FAILED: the host's address changed with the restart, so friends and old invitations are lost")
        page, address = window()
        return_after_restart(page, server, address, out)
        print("a friend joins, talks and comes back through iroh alone")


if __name__ == "__main__":
    main()
