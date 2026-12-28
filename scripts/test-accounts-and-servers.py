#!/usr/bin/env python3
"""Accounts, joining and making servers, groups of friends: in the real window.

    scripts/build-web-ui.sh --out web
    cargo build --locked -p relay-server -p relay-client --no-default-features \
        --features relay-client/web-ui-loopback,relay-client/qa-loopback-identity,relay-server/qa-loopback-identity \
        --bin relay-server --bin relay-web
    cargo build --locked --manifest-path iroh-helper/Cargo.toml --target-dir target
    xvfb-run -a python3 scripts/test-accounts-and-servers.py --client web --bin target/debug --out shots

Seven parts, each what a person does, clicked and typed in the window against
real servers. They run at the same time and take about a minute together;
name some of them to run only those.

relay-account   Create a Relay account and open Friends. On another PC, change
                one's mind on the account page, sign in with the account after
                all, and find what was waiting there.
server-account  Join with an invitation and make an account on that server: a
                name in use and a short password are explained, then it works.
                On another PC, sign in with an account from before: a wrong
                password is explained, then the old messages are there.
join            A dead address, a wrong server and a used invitation each say
                what is wrong; a good invitation lets a guest in. When the
                server was away and is back, messages arrive again by themselves.
make-a-server   Host a server on this PC, make its first account, invite a
                friend. The friend joins with that link alone, and they write to
                each other in the encrypted channel. Then both PCs lose power:
                the server, the accounts and the messages are all back. Another
                PC loses it while "Your server is ready" is still open, and
                nobody has to sign in there either. Its server is then deleted
                and a new one made, which the old saved sign-in must not stop.
                With a second server beside it, each keeps its own sign-in
                when the owner goes back and forth, and after a restart.
                Someone signed in to their own server, a friend's and the Relay
                account still is at the next start; with `--before <folder>`
                that is an update from the earlier Relay in that folder. The
                friend's server is there before their own has started. A friend
                who may invite gets a third person in with a link of their own.
groups          Two friends in a group: each reads what the other writes there,
                encrypted. One asks something in a poll, the other votes. One
                rings for the first time and is told that nobody answered.
waiting         Someone new in a group writes twice while nobody is there to let
                their Relay in, then closes Relay and opens it again. Relay
                says what still waits. Both messages arrive, in order and once,
                when the other opens Relay.
upkeep          The owner renames an emoji: the new name stays, with no error.
                Each start of Relay uses one connection to its window, and when
                that one breaks the next takes over and messages keep coming.
                Letters typed at once after Ctrl+K or on editing are all kept.

What it stands in for: the account service is a small one of its own (a real one
shows a web page to type in), iroh runs in its loopback mode, and
`launch-stack.ps1`, which needs Windows, is replaced by `STACK` below.

Standard library, Chrome or Chromium, and openssl. Everything runs on 127.0.0.1
in a temporary folder and is stopped at the end. Relay's own ports 4580, 4581
and 4583 must be free.
"""

import argparse
import base64
import concurrent.futures
import contextlib
import hashlib
import importlib.util
import json
import os
import pathlib
import re
import secrets
import shutil
import signal
import socket
import sqlite3
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid

HERE = pathlib.Path(__file__).resolve().parent


def beside(name):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), HERE / (name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ui = beside("test-web-ui")
stay = beside("test-stay-signed-in")
iroh = beside("test-iroh-join")

# The browser comes back to one fixed address on this PC, so only one Relay at a
# time can be signing in with it.
SIGNING_IN = threading.Lock()

FRIENDS_SERVER = "The Boathouse"
OWN_SERVER = "Relay House"  # What Relay names a server made on this PC.
WELCOME = "Welcome to my server."
# The connections the page opens to Relay, from the first script on.
CONNECTIONS = """
window.__connections = [];
let real = window.WebSocket;
Object.defineProperty(window, 'WebSocket', {
  configurable: true,
  get: () => real,
  set: given => {
    real = new Proxy(given, {
      construct(target, args) {
        const socket = Reflect.construct(target, args);
        if (new URL(args[0], location.href).pathname === '/gateway') window.__connections.push(socket);
        return socket;
      },
    });
  },
});
"""

# One pixel.
PICTURE = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="

THANKS = "Thanks for the invitation."
AGAIN = "We are both back."
INVITED = "Good to see you here too."
# The link an invitation dialog shows.
LINK = (
    "[...document.querySelectorAll('[role=dialog] div')].map(node => node.innerText.trim())"
    ".find(text => /^(https|relay):\\/\\/\\S+$/.test(text))"
)
EARLY = "Written as soon as I could."

# In place of scripts/launch-stack.ps1: starts the server as that script does,
# writes the same records, and like supervise-stack.ps1 stays to tidy up after it.
STACK = r'''#!PYTHON
import json, os, subprocess, sys, time, urllib.request
given = dict(zip(sys.argv[1::2], sys.argv[2::2]))
data, server = given["-DataDirectory"], given["-ServerBinary"]
address, record = given.get("-EmbeddedIPv4"), os.path.join(data, "stack-instance.json")
if os.path.exists(record):
    os.remove(record)
child = os.fork()
if child:
    for _ in range(600):
        time.sleep(0.1)
        if os.path.exists(record):
            sys.exit(0)
        if os.waitpid(child, os.WNOHANG)[0]:
            sys.exit("RELAY-REASON: The server ended at once.")
    sys.exit("RELAY-REASON: The server did not start.")
os.setsid()
command = [server, "--bind", "127.0.0.1", "--port", "4580", "--udp-port", "4581", "--data", data, "--name", "NAME"]
if address:
    command += ["--network-peer-port", given["-NetworkPeerPort"]]
    # After a crash the database is tidied up before anything is shared.
    if subprocess.run([server, "--public-hosting-status", "--data", data]).returncode:
        subprocess.run([server, "--migrate-only", "--data", data], check=True)
if os.path.exists(os.path.join(data, "slow-start")):
    time.sleep(5)  # As on a PC that has just been turned on.
running = subprocess.Popen(command)
open(os.path.join(data, "test-supervisor"), "w").write(str(os.getpid()))
while running.poll() is None:
    try:
        health = json.load(urllib.request.urlopen("http://127.0.0.1:4580/api/health", timeout=1))
        if health["pid"] == running.pid:
            break
    except OSError:
        pass
    time.sleep(0.1)
else:
    sys.exit("the server ended")
who = {"server_id": health["server_id"], "instance_id": health["instance_id"]}
managed = {**who, "pid": running.pid, "data": data, "exe": server, "url": "http://127.0.0.1:4580"}
stack = {**who, "relay_pid": running.pid, "hosting_mode": "embedded" if address else "local"}
stack["advertised_url"] = "http://%s:4580" % (address or "127.0.0.1")
if address:
    stack["embedded_ipv4"] = address
for name, value in (("managed-instance.json", managed), ("stack-instance.json", stack)):
    path = os.path.join(data, name)
    with open(path + ".new", "w") as file:
        json.dump(value, file)
    os.replace(path + ".new", path)
running.wait()
os.remove(record)
'''


class AccountService(stay.AccountService):
    """An account service people can sign up and sign in at."""

    def __init__(self, folder):
        self.waiting, self.saved = {}, {}
        super().__init__(folder)

    def visit(self, address, name=None):
        """What the browser does with the page Relay opened: `name` signs up or
        in there, or nobody does. Returns what Relay asked the page for."""
        asked = dict(urllib.parse.parse_qsl(urllib.parse.urlsplit(address).query))
        answer = {"state": asked["state"], "error": "access_denied"}
        if name:
            code = secrets.token_urlsafe(16)
            self.waiting[code] = (asked, name)
            answer = {"state": asked["state"], "code": code}
        urllib.request.urlopen(asked["redirect_uri"] + "?" + urllib.parse.urlencode(answer), timeout=10).close()
        return asked

    def token(self, sent):
        if sent.get("grant_type") == "refresh_token":
            nonce, name = self.saved.pop(sent["refresh_token"], (None, None))
        else:
            asked, name = self.waiting.pop(sent.get("code"), ({}, None))
            proof = stay.b64(hashlib.sha256(sent.get("code_verifier", "").encode()).digest())
            if proof != asked.get("code_challenge"):
                name = None
            nonce = asked.get("nonce")
        if not name:
            return super().token(sent)
        again = secrets.token_urlsafe(16)
        self.saved[again] = (nonce, name)
        return 200, {
            "access_token": secrets.token_urlsafe(16), "token_type": "Bearer", "expires_in": 300,
            "refresh_token": again, "scope": "openid profile offline_access",
            "id_token": self.identity(nonce, "account-of-" + name, name),
        }


class Pc:
    """One person's PC: Relay with its own settings, sign-ins and browser."""

    def __init__(self, bench, name, env=None):
        self.bench, self.name = bench, name
        self.folder = os.path.join(bench.folder, name)
        self.out = os.path.join(bench.out, name)
        self.opened = os.path.join(self.folder, "opened-in-browser")
        self.env = {"RELAY_DEV_VAULT": f"{self.folder}/vault", "RELAY_DEV_BROWSER": self.opened, **(env or {})}
        self.web, self.read = ui.free_port(), 0
        self.binaries = bench.binaries
        os.makedirs(self.folder)
        os.makedirs(self.out, exist_ok=True)
        self.start = ui.Programs(self.out)
        self.steps = None

    def __enter__(self):
        self.on()
        return self

    def __exit__(self, *_):
        self.start.stop()

    def on(self):
        """Opens Relay, as at every start of the PC."""
        count = self.steps.count if self.steps else 0
        page, address = ui.window(self.start, self.binaries, self.bench.options, self.folder, self.env, self.web)
        self.steps = ui.Walk(page, self.out, count)
        page.call("Page.enable")
        page.call("Page.addScriptToEvaluateOnNewDocument", source=ui.WATCH + CONNECTIONS)
        page.call("Page.navigate", url=address)

    def account_page(self):
        """The address Relay opened in the PC's own browser."""
        def look():
            if not os.path.exists(self.opened):
                return False
            self.lines = pathlib.Path(self.opened).read_text().splitlines()
            return len(self.lines) > self.read
        self.steps.until("the account page in the browser", look)
        self.read += 1
        return self.lines[self.read - 1]

    def inside(self, seconds=60):
        """Past the start screen, by itself."""
        here = lambda: self.steps.page.evaluate("location.pathname.startsWith('/channels')")
        self.steps.until("Relay opening after the start screen", here, seconds)

    def home(self):
        """The page with friends and one's own conversations."""
        self.steps.until("the button to one's own messages", lambda: self.steps.page.evaluate(
            "[...document.querySelectorAll('[aria-label]')]"
            ".some(node => /^(Home|Direct messages)/i.test(node.ariaLabel) && (node.click(), true))"))

    def paste(self, link):
        self.steps.see("Join server")  # The settings may still be closing.
        self.steps.write("input, [role=dialog] textarea", link)
        self.steps.click("Join server")

    def account(self, name, password, button):
        self.steps.see(button)  # The step before it may still be on the page.
        self.steps.write("input:not([type=password]):not([type=checkbox])", name)
        self.steps.write("input[type=password]", password)
        self.steps.click(button, last=True)

    def enter(self, community):
        """Opens the community from the list, saying yes to an open one."""
        listed = f"document.querySelector('[aria-label*={json.dumps(community)}]')"
        self.steps.until("the community in the list", lambda: self.steps.page.evaluate(f"Boolean({listed})"))
        general = "[...document.querySelectorAll('[contenteditable=true][role=textbox]')].length > 0"

        def writable():
            self.steps.try_click("Accept and continue")
            if self.steps.page.evaluate(general):
                return True
            self.steps.page.evaluate(f"{listed}?.click()")
            time.sleep(0.5)
            return False

        self.steps.until("a place to write", writable)
        # Accepting an open community can come a moment after the channel.
        time.sleep(1)
        self.steps.try_click("Accept and continue")

    def say(self, text):
        self.steps.page.evaluate("document.querySelector('[contenteditable=true][role=textbox]').focus()")
        self.steps.page.call("Input.insertText", text=text)
        self.steps.key("Enter", 13)

    def connections(self):
        return self.steps.page.evaluate("window.__connections.map(socket => socket.url)")


class Bench:
    def __init__(self, options, folder, out):
        self.options, self.folder, self.out = options, folder, out
        self.binaries = pathlib.Path(options.bin).resolve()

    def server(self, start, name, env=None, *extra, port=None, called=ui.COMMUNITY):
        port = port or ui.free_port()
        start(
            name,
            [str(self.binaries / "relay-server"), "--bind", "127.0.0.1", "--port", str(port), "--udp-port", "0"]
            + ["--data", f"{self.folder}/{name}", "--name", called, *extra],
            {**os.environ, **{key: value.replace("PORT", str(port)) for key, value in (env or {}).items()}},
        )
        server = Server(port)
        server.port = port
        server.wait()
        return server


class Server(ui.Server):
    """A friend's server with Alex, its owner, and Mira."""

    def owner(self):
        self.alex = super().owner()
        return self.alex

    def seed(self):
        super().seed()
        self.id = self.call("GET", "/api/health")["server_id"]

    def link(self, code=None, server_id=None):
        code = code or self.call("POST", "/api/invites", self.alex)["code"]
        return iroh.invitation(self.base, server_id or self.id, code)


def relay_account(bench, start):
    service = AccountService(bench.folder)
    where = {"RELAY_ACCOUNT_ISSUER": service.issuer, "RELAY_ACCOUNT_COMMUNITY_URL": "http://127.0.0.1:PORT"}
    friends = bench.server(start, "friends", where, "--people")
    env = {"RELAY_ACCOUNT_ISSUER": service.issuer, "RELAY_PEOPLE_URL": friends.base}

    asked = friends.call("POST", "/api/account-login/challenge", payload={"destination": friends.base, "register": True})
    proof = {"challenge_id": asked["challenge_id"], "id_token": service.identity(asked["nonce"], "account-of-mira", "mira")}
    mira = friends.call("POST", "/api/account-login", payload=proof)["token"]

    with SIGNING_IN, Pc(bench, "new-relay-account", env) as pc:
        steps = pc.steps
        steps.click("Create a Relay account", seconds=60)
        asked = service.visit(pc.account_page(), "noor")
        if asked.get("prompt") != "create":
            steps.stop("a new account opened the page for signing in, not the one for signing up")
        # Friends asks the account page itself; nothing to click in between.
        service.visit(pc.account_page(), "noor")
        pc.inside()
        steps.done("friends-open")

    # Meanwhile Mira asks to be friends: it belongs to the account, not the PC.
    friends.call("POST", "/api/people/requests", mira, {"handle": "noor"})

    with SIGNING_IN, Pc(bench, "old-relay-account", env) as pc:
        steps = pc.steps
        steps.click("Sign in to Relay", seconds=60)
        service.visit(pc.account_page())
        steps.see("Sign in with my browser")
        steps.done("changed-my-mind")
        steps.click("Sign in with my browser")
        asked = service.visit(pc.account_page(), "noor")
        if asked.get("prompt") == "create":
            steps.stop("signing in opened the page for making a new account")
        service.visit(pc.account_page(), "noor")
        pc.inside()
        # Its label also counts the requests, so it is found by its start.
        steps.until("the list of requests", lambda: steps.page.evaluate(
            "[...document.querySelectorAll('button, [role=tab]')]"
            ".some(node => /^Pending/.test(node.innerText.trim()) && (node.click(), true))"))
        steps.see("mira")
        steps.done("same-account-with-its-friends")


def private_calls(friends, mira, mira_id, noor_id, one, other):
    """Mira calls Noor from their conversation; her window and her Relay must agree all the way."""
    steps, them = one.steps, other.steps
    failed = "Couldn't connect to voice"

    def seats():
        members = friends.call("GET", "/api/bootstrap", mira)["voice_members"]
        return {member["user"]["id"]: member["muted"] for member in members}

    def call():
        steps.until("a button to call with", lambda: not steps.has("Connecting…"), 5)
        steps.click("Start voice call")
        steps.see("Start a voice call?")
        steps.click("Start voice call", last=True)
        them.see("Decline")

    # The panel does not wait on after the no.
    steps.until("the end of the call that was declined", lambda: not steps.has("Connecting…"), 3)

    # Hanging up while it rings ends the ringing at once.
    call()
    steps.click("Disconnect")
    them.until("the end of the ringing", lambda: not them.has("Decline"), 8)
    steps.done("hung-up-while-ringing")

    # Answered after more than 20 seconds, and muted meanwhile.
    call()
    steps.click("Mute microphone", last=True)
    asked = time.time()
    while time.time() < asked + 24:
        if steps.has(failed):
            sys.exit("FAILED: the window gave up a call that was still ringing")
        time.sleep(0.5)
    them.click("Accept")
    them.click("Skip")
    steps.until("both in the call", lambda: {mira_id, noor_id} <= set(seats()), 60)
    if not seats()[mira_id]:
        sys.exit("FAILED: the microphone was muted while it rang and is open in the call")
    steps.see("In voice chat", 60)
    steps.done("answered-late")

    # One hangs up: over for both, and no fault.
    them.click("Disconnect")
    steps.until("the end of the call", lambda: not steps.has("In voice chat"), 8)
    if steps.has("Your call ended or moved"):
        sys.exit("FAILED: a call that the other person ended is shown as a fault")
    steps.until("empty seats", lambda: not seats(), 10)
    steps.done("the-other-hung-up")


class Weekend:
    """The Friends service with Mira, Noor and a group that Mira made."""

    group = "Weekend plans"

    def __init__(self, bench, start):
        self.service = AccountService(bench.folder)
        where = {"RELAY_ACCOUNT_ISSUER": self.service.issuer, "RELAY_ACCOUNT_COMMUNITY_URL": "http://127.0.0.1:PORT"}
        self.friends = bench.server(start, "friends", where, "--people")
        self.env = {"RELAY_ACCOUNT_ISSUER": self.service.issuer, "RELAY_PEOPLE_URL": self.friends.base}
        self.mira, self.mira_id = self.account("mira")
        self.noor, self.noor_id = self.account("noor")
        self.friends.call("POST", "/api/people/requests", self.mira, {"handle": "noor"})
        self.friends.call("POST", f"/api/friends/{self.mira_id}", self.noor)

    def account(self, name):
        asked = self.friends.call(
            "POST", "/api/account-login/challenge", payload={"destination": self.friends.base, "register": True})
        proof = {"challenge_id": asked["challenge_id"],
                 "id_token": self.service.identity(asked["nonce"], "account-of-" + name, name)}
        token = self.friends.call("POST", "/api/account-login", payload=proof)["token"]
        return token, self.friends.call("GET", "/api/bootstrap", token)["user"]["id"]

    def sign_in(self, pc, name):
        with SIGNING_IN:
            pc.steps.click("Sign in to Relay", seconds=60)
            # Relay's own sign-in, then the Friends service's.
            for _ in range(2):
                self.service.visit(pc.account_page(), name)
            pc.inside()

    def make_group(self):
        made = self.friends.call(
            "POST", "/api/conversations", self.mira,
            {"name": self.group, "kind": "group", "member_ids": [self.noor_id]})
        self.friends.call("POST", f"/api/group-invitations/{made['channel_id']}/accept", self.noor)
        return made["channel_id"]

    def ready(self, pc):
        find = "document.querySelector('[contenteditable=true][role=textbox]')"
        pc.steps.click(self.group, seconds=60)
        pc.steps.until("a place to write", lambda: pc.steps.page.evaluate(f"Boolean({find})"))


def waiting(bench, start):
    weekend = Weekend(bench, start)
    channel = weekend.make_group()
    first, second = "Is the cabin free?", "I can bring food."
    sent = lambda: weekend.friends.call("GET", f"/api/messages?channel_id={channel}", weekend.noor)
    with Pc(bench, "mira", weekend.env) as one, Pc(bench, "noor", weekend.env) as other:
        # Mira's Relay looks after the group's keys, and closes before Noor's
        # is there for the first time.
        weekend.sign_in(one, "mira")
        weekend.ready(one)
        one.say("Here we are.")
        one.steps.until("the first message on the server", lambda: len(sent()) == 1)
        one.start.stop()

        weekend.sign_in(other, "noor")
        weekend.ready(other)
        other.say(first)
        other.steps.see("Your message is sent as soon as that is done.")
        other.say(second)
        other.steps.see(second)
        time.sleep(2)
        other.steps.done("waiting-for-keys")
        other.start.stop()
        if len(sent()) != 1:
            sys.exit("FAILED: a message left without its keys")

        other.on()
        other.inside()
        weekend.ready(other)
        other.steps.see("Waiting since before Relay restarted")
        for text in (first, second):
            other.steps.see(text)
        other.steps.done("still-waiting-after-a-restart")

        one.on()
        one.inside()
        weekend.ready(one)
        for pc in (one, other):
            for text in (first, second):
                pc.steps.see(text, 90)
        other.steps.until("the end of the notice", lambda: not other.steps.has("Waiting since before Relay restarted"))
        other.steps.done("sent-by-itself")

        # Nothing is left to send at the next start.
        other.start.stop()
        other.on()
        other.inside()
        weekend.ready(other)
        other.steps.see(second)
        time.sleep(5)
        for pc in (one, other):
            # Only the messages: the page also reads a new one out ("Direct message from noor: ...").
            shown = pc.steps.page.evaluate(
                "[...document.querySelectorAll('[role=article][data-message-id]')].map(row => row.innerText).join('\\n')")
            if not shown.count(first) == shown.count(second) == 1 or shown.index(first) > shown.index(second):
                pc.steps.stop(f"the messages are not there once and in order: {shown!r}")
        if len(sent()) != 3:
            sys.exit(f"FAILED: {len(sent())} messages on the server, not 3")
        other.steps.done("once-each")


def groups(bench, start):
    weekend = Weekend(bench, start)
    friends, env, group = weekend.friends, weekend.env, weekend.group
    mira, mira_id, noor, noor_id = weekend.mira, weekend.mira_id, weekend.noor, weekend.noor_id
    ready = weekend.ready

    with Pc(bench, "mira", env) as one, Pc(bench, "noor", env) as other:
        weekend.sign_in(one, "mira")
        weekend.sign_in(other, "noor")
        # The group comes while both windows are open.
        channel = weekend.make_group()
        both(lambda: ready(one), lambda: ready(other))
        one.say("Shall we go somewhere?")
        other.steps.see("Shall we go somewhere?", 90)
        other.say("Yes, but where?")
        one.steps.see("Yes, but where?")
        one.steps.done("we-read-each-other")
        kept = json.dumps(friends.call("GET", f"/api/messages?channel_id={channel}", mira))
        if "somewhere" in kept or "where" in kept:
            sys.exit("FAILED: the Friends service can read what is written in a group")

        # A reaction reaches the other person, who can see whose it is.
        other.say("+:thumbsup:")
        thumb = "document.querySelector('button[aria-label*=\"1 reaction\"]')"
        spot = f"(b => b && [b.x + b.width / 2, b.y + b.height / 2])({thumb}?.getBoundingClientRect())"
        one.steps.until("the reaction", lambda: one.steps.page.evaluate(spot))
        x, y = one.steps.page.evaluate(spot)
        for off in (3, 0):
            one.steps.page.call("Input.dispatchMouseEvent", type="mouseMoved", x=x + off, y=y)
        one.steps.see("reacted by noor")
        one.steps.done("who-reacted")

        steps = one.steps
        steps.click("Open menu")
        steps.click("Create poll")
        steps.see("Create a poll")
        steps.write("textarea", "Beach or forest?")
        steps.click("Post")
        steps.see("Add at least two different answers.")
        steps.done("a-poll-needs-answers")
        steps.write("input[aria-label='Answer 1']", "Beach")
        steps.write("input[aria-label='Answer 2']", "Forest")
        steps.click("Post")
        steps.until("the end of the form", lambda: not steps.has("Create a poll"))
        for pc in (one, other):
            pc.steps.see("Beach or forest?")
        other.steps.click("Forest", last=True)
        other.steps.click("Vote", last=True)
        other.steps.see("1 vote")
        steps.see("1 vote")
        for pc in (one, other):
            pc.steps.done("voted")

        # Mira has not been in any call yet, and Noor says no.
        one.home()
        steps.click("Friends")
        steps.until("the list of friends", lambda: not steps.has("Beach or forest?"))
        steps.click("noor", last=True)
        steps.click("Message")
        steps.until("the conversation with noor", lambda: steps.page.evaluate(
            "/\\d$/.test(location.pathname) && !document.body.innerText.includes('Beach or forest?')"))
        steps.click("Start voice call")
        steps.see("Start a voice call?")
        steps.click("Start voice call", last=True)
        steps.see("Set up your sound")
        steps.click("Skip")
        other.steps.click("Decline")
        steps.see("The call was not answered.")
        steps.done("nobody-answered")
        private_calls(friends, mira, mira_id, noor_id, one, other)

        # Once they are no longer friends, a call is not offered.
        friends.call("DELETE", f"/api/friends/{noor_id}", mira)
        grey = "[...document.querySelectorAll('[aria-label=\"Private calls are between friends\"]')].length"
        steps.until("both call buttons turning grey", lambda: steps.page.evaluate(grey) == 2)
        if steps.page.evaluate("Boolean(document.querySelector('[aria-label=\"Start voice call\"]'))"):
            steps.stop("a call is still offered to someone who is not a friend")
        steps.done("no-call-without-friendship")


def server_account(bench, start):
    server = bench.server(start, "accounts-server")
    server.seed()
    server.say(ui.HELLO)
    # Written before Mira ever opens Relay on this PC.
    server.call("POST", "/api/channels", server.alex, {"name": "news", "kind": "text"})
    news = next(c["id"] for c in server.call("GET", "/api/bootstrap", server.alex)["channels"] if c["name"] == "news")
    mira = server.call("GET", "/api/bootstrap", server.mira)["user"]["id"]
    for number in range(30):
        server.call("POST", "/api/messages", server.alex, {
            "content": f"@Mira news number {number}", "client_id": uuid.uuid4().hex, "channel_id": news,
            "mentions": [mira]})

    def unread():
        states = server.call("GET", "/api/bootstrap", server.mira)["read_states"]
        return next(((state["unread_count"], state["mention_count"]) for state in states if state["channel_id"] == news), (0, 0))

    def new():
        with Pc(bench, "new-server-account") as pc:
            steps = pc.steps
            steps.click("I have an invitation", seconds=60)
            pc.paste(server.link())
            steps.see(f"Join {ui.COMMUNITY}")
            steps.click("Use an account instead")
            pc.account("Mira", ui.PASSWORD, "Create account and join")
            steps.see("Username is already taken")
            steps.done("name-in-use")
            pc.account("Noor", "short", "Create account and join")
            steps.until("a word about the short password", lambda: steps.page.evaluate(
                "/password.*(10|short)/i.test([...document.querySelectorAll('[role=dialog] [role=alert]')]"
                ".map(node => node.innerText).join(' '))"))
            steps.done("password-too-short")
            pc.account("Noor", ui.PASSWORD, "Create account and join")
            pc.inside()
            pc.enter(ui.COMMUNITY)
            steps.see(ui.HELLO)
            pc.say(ui.REPLY)
            steps.until("the new member's message on the server", lambda: server.heard(ui.REPLY))
            steps.done("joined-and-writing")
        if not server.call("POST", "/api/login", payload={"username": "Noor", "password": ui.PASSWORD})["token"]:
            sys.exit("FAILED: the new account cannot sign in")

    def old():
        with Pc(bench, "old-server-account") as pc:
            steps = pc.steps
            steps.click("Continue as guest", seconds=60)
            steps.click("Saved servers and other options")
            steps.click("Sign in to a server")
            steps.write("input:not([type=password])", server.base)
            steps.click("Continue")
            steps.see(f"Sign in to {ui.COMMUNITY}")
            pc.account("Mira", ui.PASSWORD + "?", "Sign in")
            steps.see("Wrong username or password")
            steps.done("wrong-password")
            # The name stays; only the password is typed again.
            steps.write("input[type=password]", ui.PASSWORD)
            steps.click("Sign in", last=True)
            pc.inside()
            pc.enter(ui.COMMUNITY)
            steps.see(ui.HELLO)
            steps.done("signed-in-with-my-messages")
            if unread() != (30, 30):
                steps.stop(f"the server counts {unread()} unread messages and mentions, not 30 of each")
            steps.click("news")
            steps.see("news number 29")
            if re.search(r"since [^\n]*(2014|2015)", steps.page.evaluate("document.body.innerText")):
                steps.stop("the unread messages are said to be from 2015")
            steps.done("news-open")
            steps.key("Escape", 27)
            steps.until("the channel to count as read", lambda: unread() == (0, 0))
            steps.done("news-read")

    both(new, old)


def join(bench, start):
    server = bench.server(start, "join-server")
    server.seed()
    used = server.call("POST", "/api/invites", server.alex)["code"]
    server.call("POST", "/api/register", payload={"username": "Early", "password": ui.PASSWORD, "invite": used})

    with Pc(bench, "guest") as pc:
        steps = pc.steps
        steps.click("I have an invitation", seconds=60)
        dead = iroh.invitation(f"http://127.0.0.1:{ui.free_port()}", server.id, "code")
        pc.paste(dead)
        steps.see("Your friend's server didn't respond", 20)
        steps.done("nobody-there")
        steps.click("Use another invitation")
        pc.paste(server.link(server_id="00000000-0000-4000-8000-000000000000"))
        steps.until("a refusal of the wrong server", lambda: steps.has("Try again") or steps.has("is not the server"), 20)
        steps.done("wrong-server")
        steps.click("Use another invitation")
        pc.paste(server.link(used))
        steps.see(f"Join {ui.COMMUNITY}")
        steps.write("input:not([type=password])", "Guest")
        steps.click("Join", last=True)
        steps.see("already been used or has expired")
        steps.done("used-invitation")
        iroh.close(steps)
        steps.click("I have an invitation")
        pc.paste(server.link())
        steps.see(f"Join {ui.COMMUNITY}")
        steps.write("input:not([type=password])", "Guest")
        steps.click("Join", last=True)
        pc.inside()
        pc.enter(ui.COMMUNITY)
        server.say(ui.HELLO)
        steps.see(ui.HELLO)
        steps.done("guest-inside")

        start.stop("join-server")
        time.sleep(2)
        bench.server(start, "join-server", port=server.port)
        server.say(AGAIN)
        steps.see(AGAIN, 60)
        pc.say(ui.REPLY)
        steps.until("the guest's message after the break", lambda: server.heard(ui.REPLY), 60)
        steps.done("connected-again")


def listening_on(port):
    with socket.socket() as probe:
        return probe.connect_ex(("127.0.0.1", port)) == 0


def make_a_server(bench, start):
    for port in (4580, 4581):
        with socket.socket() as probe:
            probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            try:
                probe.bind(("127.0.0.1", port))
            except OSError:
                sys.exit(f"FAILED: another program uses port {port}; is a Relay server running here?")
    # Laid out as an installed Relay, which is how Relay finds these.
    package = pathlib.Path(bench.folder) / "package"
    (package / "dist").mkdir(parents=True)
    (package / "scripts").mkdir()
    shutil.copy2(bench.binaries / "relay-server", package / "dist" / "relay-server")
    (package / "dist" / "livekit-server.exe").write_text("the test has no video server\n")
    script = package / "scripts" / "launch-stack.ps1"
    script.write_text(STACK.replace("PYTHON", sys.executable, 1).replace('"NAME"', json.dumps(OWN_SERVER)))
    script.chmod(0o755)
    listening = pathlib.Path(bench.folder) / "iroh-listens-on"
    helper = {"RELAY_IROH_HELPER": str(bench.binaries / "relay-iroh")}

    def settings(data):
        return {
            **helper,
            "RELAY_SERVER_PATH": str(package / "dist" / "relay-server"),
            "RELAY_SERVER_DATA_DIR": str(data),
            "RELAY_DEV_IROH_HOSTED": str(listening),
        }

    def host(owner):
        steps = owner.steps
        # The address says /channels for a moment before it is known that nobody is signed in.
        steps.until("the window", lambda: steps.has("Continue as guest") or steps.has("Create server"), 60)
        if steps.page.evaluate("!location.pathname.startsWith('/channels')"):
            steps.click("Continue as guest", seconds=60)
            steps.click("Host a server on this PC")
        steps.click("Create server")
        steps.see("Create the first account", 60)
        steps.done("server-started")
        # Sharing starts the server anew. Somebody who never finishes a request
        # keeps the old one from ending at once.
        half = socket.create_connection(("127.0.0.1", 4580))
        half.sendall(b"GET /api/health HTTP/1.1\r\nHost: x\r\n")
        owner.account("Olga", ui.PASSWORD, "Create the first account")
        steps.see("Your server is ready.", 90)
        half.close()
        steps.done("server-ready")
        return steps

    def another(owner):
        owner.steps.click("User settings")
        owner.steps.click("Network")
        owner.steps.click("Host a server on this PC")

    def power_cut():
        for running in data.rglob("test-supervisor"):
            try:
                os.killpg(int(running.read_text()), signal.SIGKILL)
            except (OSError, ValueError):
                pass

    data = pathlib.Path(bench.folder) / "hurried-server"
    try:
        with Pc(bench, "owner-in-a-hurry", settings(data)) as owner:
            host(owner)
            owner.start.stop()
            power_cut()
            owner.on()
            owner.inside()
            owner.enter(OWN_SERVER)
            owner.steps.done("still-signed-in")
            # Someone who starts over deletes the server and Relay's settings;
            # Windows still has the sign-in of the old server at this address.
            owner.start.stop()
            power_cut()
            shutil.rmtree(data)
            for left in ("config", "profile", "browser"):
                shutil.rmtree(os.path.join(owner.folder, left), ignore_errors=True)
            listening.unlink(missing_ok=True)
            owner.on()
            host(owner)
            owner.start.stop()
            owner.on()
            owner.inside()
            owner.enter(OWN_SERVER)
            owner.steps.done("signed-in-to-the-new-server")
            # A second server at the same address: both keep their sign-in.
            owner.say(WELCOME)
            another(owner)
            host(owner)
            owner.steps.click("Later")
            owner.steps.until("the end of the dialog", lambda: not owner.steps.has("Your server is ready"))
            owner.steps.key("Escape", 27)
            owner.enter(OWN_SERVER)
            owner.steps.until("the second server's own empty channel", lambda: not owner.steps.has(WELCOME))
            owner.say(THANKS)
            owner.steps.done("in-my-second-server")
            for own, other in ((WELCOME, THANKS), (THANKS, WELCOME)):
                another(owner)
                owner.steps.see("Servers hosted on this PC")
                owner.steps.click(OWN_SERVER, last=True)
                owner.steps.click("Open local server")
                owner.steps.see("Your server is ready.", 60)
                owner.steps.click("Done")
                # While a dialog goes away, Escape is still its own, in both windows.
                owner.steps.until("the end of the dialog", lambda: not owner.steps.has("Your server is ready."))
                owner.steps.key("Escape", 27)

                def reads():
                    owner.enter(OWN_SERVER)
                    owner.steps.page.evaluate(f"document.querySelector('[aria-label*={json.dumps(OWN_SERVER)}]')?.click()")
                    return owner.steps.has(own)

                owner.steps.until("the message written there before", reads, 60)
                if owner.steps.has(other):
                    owner.steps.stop("the other server's message is shown")
                owner.steps.done("back-without-signing-in")
            owner.start.stop()
            power_cut()
            for server in pathlib.Path(bench.folder).rglob("test-supervisor"):
                server.with_name("slow-start").touch()
            owner.on()
            owner.inside()
            owner.enter(OWN_SERVER)
            owner.steps.see(THANKS, 60)
            if len(owner.connections()) != 1:
                owner.steps.stop("the page had to connect again while the server on this PC started")
            owner.steps.done("still-signed-in-to-the-second")
    finally:
        power_cut()
    listening.unlink(missing_ok=True)

    # The sign-ins an earlier Relay saved are still there after an update.
    data = pathlib.Path(bench.folder) / "kept-server"
    service = AccountService(bench.folder)
    where = {"RELAY_ACCOUNT_ISSUER": service.issuer, "RELAY_ACCOUNT_COMMUNITY_URL": "http://127.0.0.1:PORT"}
    friends = bench.server(start, "friends", where, "--people")
    account = {"RELAY_ACCOUNT_ISSUER": service.issuer, "RELAY_PEOPLE_URL": friends.base}
    asked = friends.call("POST", "/api/account-login/challenge", payload={"destination": friends.base, "register": True})
    proof = {"challenge_id": asked["challenge_id"], "id_token": service.identity(asked["nonce"], "account-of-mira", "mira")}
    mira = friends.call("POST", "/api/account-login", payload=proof)["token"]
    theirs = bench.server(start, "a-friends-server", called=FRIENDS_SERVER)
    theirs.seed()
    try:
        with Pc(bench, "everywhere", {**settings(data), **account}) as pc:
            if bench.options.before:
                pc.start.stop()
                pc.binaries = pathlib.Path(bench.options.before).resolve()
                pc.on()
            with SIGNING_IN:
                pc.steps.click("Sign in to Relay", seconds=60)
                for _ in range(2):
                    service.visit(pc.account_page(), "noor")
                pc.inside()
            another(pc)
            host(pc)
            pc.steps.click("Later")
            pc.steps.click("Add a community")
            pc.paste(theirs.link())
            pc.steps.see(f"Join {FRIENDS_SERVER}")
            pc.steps.click("Use a server account")
            pc.account("Noor", ui.PASSWORD, "Create account and join")
            pc.steps.until("the end of the dialog", lambda: not pc.steps.has(f"Join {FRIENDS_SERVER}"), 60)
            pc.steps.key("Escape", 27)
            pc.enter(FRIENDS_SERVER)
            pc.enter(OWN_SERVER)
            pc.steps.done("signed-in-everywhere")
            pc.start.stop()

            pc.binaries = bench.binaries
            for _ in range(2):
                pc.on()
                pc.inside()
                theirs.say(ui.HELLO)
                pc.enter(FRIENDS_SERVER)
                pc.steps.see(ui.HELLO, 60)
                pc.enter(OWN_SERVER)
                pc.steps.done("still-signed-in-to-both-servers")
                friends.call("POST", "/api/people/requests", mira, {"handle": "noor"})
                pc.home()
                pc.steps.until("the list of requests", lambda: pc.steps.page.evaluate(
                    "[...document.querySelectorAll('button, [role=tab]')]"
                    ".some(node => /^Pending/.test(node.innerText.trim()) && (node.click(), true))"))
                pc.steps.see("mira")
                pc.steps.done("still-signed-in-to-friends")
                pc.start.stop()

            # The friend's server was open last and shows at once, while one's
            # own is still starting. Who goes there writes as soon as they can.
            pc.on()
            pc.inside()
            pc.enter(OWN_SERVER)
            path = "location.pathname.split('/')[2]"
            pc.steps.page.evaluate(f"document.querySelector('[aria-label*={json.dumps(OWN_SERVER)}]').click()")
            pc.steps.until("my own server", lambda: pc.steps.page.evaluate(path) != "@me")
            own = pc.steps.page.evaluate(path)
            pc.steps.page.evaluate(f"document.querySelector('[aria-label*={json.dumps(FRIENDS_SERVER)}]').click()")
            pc.steps.until("the friend's server", lambda: pc.steps.page.evaluate(path) not in ("@me", own))
            pc.steps.see(ui.HELLO)
            time.sleep(3)  # Until Relay has noted where one was.
            pc.start.stop()
            power_cut()
            for server in data.rglob("test-supervisor"):
                server.with_name("slow-start").touch()
            pc.on()
            pc.inside()
            pc.steps.see("Message #general")
            if listening_on(4580):
                pc.steps.stop("the friend's server waited for the one on this PC")
            pc.steps.done("at-my-friends-before-my-server-runs")
            pc.steps.page.evaluate(f"document.querySelector('[aria-label*={json.dumps(OWN_SERVER)}]').click()")
            pc.steps.see(f"Connecting to {OWN_SERVER}")
            pc.steps.until("a place to write", lambda: pc.steps.page.evaluate(
                f"{path} === {json.dumps(own)} && Boolean(document.querySelector('[contenteditable=true][role=textbox]'))"))
            pc.say(EARLY)
            pc.steps.see(EARLY)
            time.sleep(5)
            if pc.steps.has("didn't send") or pc.steps.has("another server right now"):
                pc.steps.stop("the message was refused")
            if len(pc.connections()) != 1:
                pc.steps.stop("the page had to connect again while the server on this PC started")
            pc.start.stop()
            pc.on()
            pc.inside()
            pc.steps.see(EARLY, 60)
            pc.steps.done("written-as-soon-as-my-server-was-there")
            pc.start.stop()
    finally:
        power_cut()
    listening.unlink(missing_ok=True)

    data = pathlib.Path(bench.folder) / "own-server"
    try:
        with Pc(bench, "owner", settings(data)) as owner:
            steps = host(owner)
            steps.click("Invite friends")
            steps.see("Send this link to a friend")
            link = steps.page.evaluate(LINK)
            if not link:
                steps.stop("the invitation shows no link")
            steps.click("Done")
            owner.inside()
            owner.enter(OWN_SERVER)

            # Without iroh's directory the friend is told where the host listens.
            friend = Pc(bench, "friend", {**helper, "RELAY_IROH_DIRECT": listening.read_text()})
            with friend:
                friend.steps.click("I have an invitation", seconds=60)
                friend.paste(link)
                friend.steps.see(f"Join {OWN_SERVER}", 60)
                friend.steps.write("input:not([type=password])", "Freja")
                friend.steps.click("Join", last=True)
                friend.inside()
                friend.enter(OWN_SERVER)
                owner.say(WELCOME)
                friend.steps.see(WELCOME, 60)
                friend.say(THANKS)
                steps.see(THANKS, 60)
                steps.done("friend-is-here")
                friend.steps.done("in-my-friends-server")
                for file in data.glob("relay.sqlite3*"):
                    if WELCOME.encode() in file.read_bytes():
                        steps.stop(f"the encrypted message lies readable in the server's {file.name}")

                friend.start.stop()
                owner.start.stop()
                power_cut()
                listening.unlink()
                # From here on the friend may invite others.
                with contextlib.closing(sqlite3.connect(data / "relay.sqlite3")) as db, db:
                    db.execute("UPDATE users SET role='moderator' WHERE role='guest'")

                owner.on()
                owner.inside()
                owner.enter(OWN_SERVER)
                owner.steps.see(THANKS, 60)
                owner.steps.done("my-server-is-back")
                owner.steps.until("sharing with friends again", listening.exists, 60)
                friend.env["RELAY_IROH_DIRECT"] = listening.read_text()
                friend.on()
                friend.inside()
                friend.enter(OWN_SERVER)
                friend.steps.see(WELCOME, 60)
                friend.say(AGAIN)
                owner.steps.see(AGAIN, 60)
                friend.steps.done("back-at-my-friends")

                # Their invitation must carry the way to a server they do not run.
                asked = friend.steps
                asked.until("the channel's menu", lambda: asked.has("Copy invitation to this channel") or asked.page.evaluate(
                    "[...document.querySelectorAll('[aria-label]')].filter(node => /^general/.test(node.ariaLabel)).forEach(node => {"
                    "const at = node.getBoundingClientRect(); node.dispatchEvent(new MouseEvent('contextmenu',"
                    "{bubbles: true, cancelable: true, button: 2, clientX: at.x + 9, clientY: at.y + 9}))})"))
                asked.click("Copy invitation to this channel")
                asked.see("Send this link to a friend")
                link = asked.page.evaluate(LINK)
                asked.done("i-invite-somebody-too")
                with Pc(bench, "friend-of-a-friend", friend.env | {"RELAY_DEV_VAULT": f"{bench.folder}/friend-of-a-friend/vault"}) as third:
                    third.steps.click("I have an invitation", seconds=60)
                    third.paste(link)
                    third.steps.see(f"Join {OWN_SERVER}", 60)
                    third.steps.write("input:not([type=password])", "Frida")
                    third.steps.click("Join", last=True)
                    third.inside()
                    third.enter(OWN_SERVER)
                    owner.say(INVITED)
                    third.steps.see(INVITED, 60)
                    third.steps.done("invited-by-a-friend")

                # In a second community their name is there already, and the
                # Account page is about the community that is open.
                asked.click("Done")
                second = bench.server(start, "second-server", called=FRIENDS_SERVER)
                second.seed()
                asked.click("User settings")
                asked.click("Network")
                asked.click("Add a community")
                friend.paste(second.link())
                asked.see(f"Join {FRIENDS_SERVER}", 60)
                asked.until("the name already filled in", lambda: asked.page.evaluate(
                    "[...document.querySelectorAll('[role=dialog] input')].some(field => field.value === 'Freja')"))
                asked.done("my-name-is-there")
                asked.click("Join", last=True)
                asked.until("the end of the dialog", lambda: not asked.has(f"Join {FRIENDS_SERVER}"), 60)
                asked.key("Escape", 27)
                for community in (FRIENDS_SERVER, OWN_SERVER):
                    friend.enter(community)
                    asked.until(f"{community} on the screen", lambda: (asked.page.evaluate(
                        f"document.querySelector('[aria-label*={json.dumps(community)}]')?.click()"), time.sleep(1),
                        asked.page.evaluate(f"document.title.includes({json.dumps(community)})"))[2])
                    asked.click("User settings")
                    asked.click("Account")
                    asked.see(f"Your account in {community}")
                    asked.done("account-page")
                    asked.key("Escape", 27)
    finally:
        power_cut()
        for log in data.glob("logs/*.log"):
            shutil.copy(log, bench.out)


def fast_typing(page, rounds=8, word="snacks"):
    """Types right after opening the quick switcher and after starting to edit
    a message, and tells what did not end up whole in the right field."""
    def press(key, code, modifiers=0, text=None):
        for kind in ("keyDown", "keyUp"):
            extra = {"text": text} if text and kind == "keyDown" else {}
            page.call("Input.dispatchKeyEvent", type=kind, key=key, windowsVirtualKeyCode=code, modifiers=modifiers,
                      code=f"Key{key.upper()}" if len(key) == 1 else key, **extra)

    def look(script, wanted):
        for _ in range(60):
            if page.evaluate(script) == wanted:
                return True
            time.sleep(0.05)
        return False

    ways = {
        "the quick switcher": (("k", 75, 2), "document.querySelector('input[data-flx^=\"search.quick-switcher\"]')", "value", ""),
        "editing a message": (("ArrowUp", 38), "document.querySelector('[data-message-id] [contenteditable=true]')",
                              "innerText", ui.REPLY),
    }
    composer = ("[...document.querySelectorAll('[contenteditable=true][data-flx*=lexical-composer-input]')]"
                ".find(node => !node.closest('[data-message-id]'))")
    clean = r"?.replace(/[\u200b\ufeff\n]/g, '')"
    lost = []
    # The next picture comes late, as on a slow PC: what waits for it comes after the letters.
    # What gave up waiting is not called, as in the browser itself.
    page.evaluate("window.__frame = requestAnimationFrame; window.__unframe = cancelAnimationFrame;"
                  "window.requestAnimationFrame = call => setTimeout(() => __frame(call), 60);"
                  "window.cancelAnimationFrame = id => clearTimeout(id)")
    for number in range(rounds):
        for way, (shortcut, field, what, before) in ways.items():
            page.evaluate(f"{composer}.focus()")
            time.sleep(0.1 + number % 5 * 0.02)
            press(*shortcut)
            time.sleep(number % 4 * 0.02)
            for letter in word:
                press(letter, ord(letter.upper()), text=letter)
            if not look(f"{field}?.{what}{clean}", before + word):
                lost.append(f"{way} held {page.evaluate(f'{field}?.{what}')!r}")
            for _ in range(20):  # The first one only empties the quick switcher.
                if not page.evaluate(f"Boolean({field})"):
                    break
                press("Escape", 27)
                time.sleep(0.1)
            rest = page.evaluate(f"{composer}.innerText{clean}")
            if rest:
                lost.append(f"{way} left {rest!r} in the channel's field")
                page.evaluate(f"{composer}.focus()")
                for _ in rest:
                    press("Backspace", 8)
    page.evaluate("window.requestAnimationFrame = window.__frame; window.cancelAnimationFrame = window.__unframe")
    return lost


def upkeep(bench, start):
    server = bench.server(start, "upkeep-server")
    server.seed()
    server.call("PUT", "/api/assets/emoji/wave", server.alex, {"image_base64": PICTURE})
    names = lambda: [asset["name"] for asset in server.call("GET", "/api/assets", server.alex)]

    with Pc(bench, "owner-at-work") as pc:
        steps = pc.steps
        steps.click("Continue as guest", seconds=60)
        steps.click("Saved servers and other options")
        steps.click("Sign in to a server")
        steps.write("input:not([type=password])", server.base)
        steps.click("Continue")
        steps.see(f"Sign in to {ui.COMMUNITY}")
        pc.account("Alex", ui.PASSWORD, "Sign in")
        pc.inside()
        pc.enter(ui.COMMUNITY)

        for which in ("second", "third"):
            pc.start.stop()
            pc.on()
            steps = pc.steps
            pc.inside()
            pc.enter(ui.COMMUNITY)
            server.say(f"Hello at the {which} start")
            steps.see(f"Hello at the {which} start")
            opened = pc.connections()
            if len(opened) != 1:
                steps.stop(f"the {which} start used {len(opened)} connections, not one: {opened}")
        steps.done("one-connection-for-a-start")

        steps.page.evaluate("window.__relayWs.close(window.__connections[0]._conn, 1006, 'broken by the test')")
        steps.until("a new connection", lambda: len(pc.connections()) == 2)
        server.say(AGAIN)
        steps.see(AGAIN)
        pc.say(ui.REPLY)
        steps.until("the owner's message after the break", lambda: server.heard(ui.REPLY))
        if len(pc.connections()) != 2:
            steps.stop(f"connecting again took more than one connection: {pc.connections()}")
        steps.done("connected-again")

        # Somebody who types at once, on a slow PC: no letter may get lost.
        lost = fast_typing(steps.page)
        if lost:
            steps.stop("typing at once lost letters:\n  " + "\n  ".join(lost))
        steps.done("typed-at-once")

        steps.click(ui.COMMUNITY)
        steps.click("Community settings")
        steps.click("Emoji")
        name = "[...document.querySelectorAll('[data-flx*=\"idle-button.start-edit\"]')]"
        steps.until("the emoji's name", lambda: steps.page.evaluate(
            f"{name}.some(node => /wave/.test(node.innerText) && (node.click(), true))"))
        steps.until("the field for the name", lambda: steps.page.evaluate(
            "document.activeElement.isContentEditable && document.execCommand('selectAll')"))
        steps.page.call("Input.insertText", text="wave_hello")
        steps.key("Enter", 13)
        steps.until("the new name on the server", lambda: names() == ["wave_hello"])
        # Long enough for a second save, and for taking the first one back.
        for _ in range(12):
            time.sleep(0.25)
            if steps.has("Couldn't rename") or names() != ["wave_hello"]:
                steps.stop(f"renaming the emoji went wrong; on the server it is {names()}")
        steps.see("wave_hello")
        steps.done("emoji-renamed")


def both(*parts):
    with concurrent.futures.ThreadPoolExecutor(len(parts)) as pool:
        for part in [pool.submit(part) for part in parts]:
            part.result()


PARTS = {
    "relay-account": relay_account,
    "server-account": server_account,
    "join": join,
    "make-a-server": make_a_server,
    "groups": groups,
    "waiting": waiting,
    "upkeep": upkeep,
}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("parts", nargs="*", metavar="part", help="which parts to run: " + ", ".join(PARTS))
    parser.add_argument("--client", required=True, help="folder or web.zip from build-web-ui.sh")
    parser.add_argument("--bin", required=True, help="folder with relay-server, relay-web and a debug relay-iroh")
    parser.add_argument("--out", required=True, help="folder for pictures and logs")
    parser.add_argument("--browser")
    parser.add_argument("--before", help="folder with the relay-web of an earlier Relay, to update from in make-a-server")
    options = parser.parse_args()
    unknown = set(options.parts) - set(PARTS)
    if unknown:
        parser.error("no such part: " + ", ".join(sorted(unknown)))
    out = os.path.abspath(options.out)
    began = time.monotonic()

    def run(name):
        started = time.monotonic()
        place = os.path.join(out, name)
        os.makedirs(place, exist_ok=True)
        for old in pathlib.Path(place).rglob("*.png"):
            old.unlink()
        error = None
        # The real path: Relay refuses a server folder behind a link.
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder, ui.Programs(place) as start:
            try:
                PARTS[name](Bench(options, os.path.realpath(folder), place), start)
            except SystemExit as stopped:
                error = str(stopped)
            except Exception as fault:  # noqa: BLE001 - the other parts still finish
                error = f"FAILED: {type(fault).__name__}: {fault}"
        return name, time.monotonic() - started, error

    names = options.parts or list(PARTS)
    with concurrent.futures.ThreadPoolExecutor(len(names)) as pool:
        results = list(pool.map(run, names))
    print()
    for name, seconds, error in results:
        print(f"{'FAILED' if error else 'ok    '}  {name:15} {seconds:4.0f} s")
    print(f"\n{time.monotonic() - began:.0f} seconds in all; pictures and logs in {out}")
    for name, _, error in results:
        if error:
            print(f"\n--- {name} ---\n{error}")
    sys.exit(any(error for _, _, error in results))


if __name__ == "__main__":
    main()
