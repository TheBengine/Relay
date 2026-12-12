#!/usr/bin/env python3
"""Take pictures of a running relay-web window through the DevTools protocol.

For test runs only. Start relay-web built with the feature `web-ui-proof` and
`RELAY_WEB_PROOF_PORT=<port>` set (the window then stays off the desktop), or
any Chromium with `--remote-debugging-port=<port>` showing the loopback page.

    python scripts/web-ui-proof.py --port 9333 --out shots \
        --username Alex --password ... --community "The Commons"

Standard library only. Writes 1-sign-in.png, 2-home.png, 3-community.png and
text.txt (the page's visible text) into --out.
"""

import argparse
import base64
import json
import os
import socket
import struct
import sys
import time
import urllib.request


class Page:
    """A minimal WebSocket client speaking the DevTools protocol to one page."""

    def __init__(self, url):
        assert url.startswith("ws://"), url
        host_port, _, path = url[5:].partition("/")
        host, _, port = host_port.partition(":")
        self.sock = socket.create_connection((host, int(port)), timeout=30)
        key = base64.b64encode(os.urandom(16)).decode()
        self.sock.sendall(
            (
                f"GET /{path} HTTP/1.1\r\nHost: {host_port}\r\nUpgrade: websocket\r\n"
                f"Connection: Upgrade\r\nSec-WebSocket-Key: {key}\r\n"
                "Sec-WebSocket-Version: 13\r\n\r\n"
            ).encode()
        )
        head = b""
        while b"\r\n\r\n" not in head:
            head += self._read(1)
        if b" 101 " not in head.split(b"\r\n", 1)[0]:
            raise RuntimeError(head.decode(errors="replace"))
        self.next_id = 0

    def _read(self, count):
        data = b""
        while len(data) < count:
            chunk = self.sock.recv(count - len(data))
            if not chunk:
                raise RuntimeError("the page closed the connection")
            data += chunk
        return data

    def _send(self, text):
        payload = text.encode()
        mask = os.urandom(4)
        head = bytes([0x81])
        if len(payload) < 126:
            head += bytes([0x80 | len(payload)])
        elif len(payload) < 65536:
            head += bytes([0x80 | 126]) + struct.pack(">H", len(payload))
        else:
            head += bytes([0x80 | 127]) + struct.pack(">Q", len(payload))
        masked = bytes(byte ^ mask[index % 4] for index, byte in enumerate(payload))
        self.sock.sendall(head + mask + masked)

    def _message(self):
        text = b""
        while True:
            first, second = self._read(2)
            length = second & 0x7F
            if length == 126:
                (length,) = struct.unpack(">H", self._read(2))
            elif length == 127:
                (length,) = struct.unpack(">Q", self._read(8))
            payload = self._read(length)
            opcode = first & 0x0F
            if opcode == 8:
                raise RuntimeError("the page closed the connection")
            if opcode in (0, 1):
                text += payload
                if first & 0x80:
                    return json.loads(text)

    def call(self, method, **params):
        self.next_id += 1
        self._send(json.dumps({"id": self.next_id, "method": method, "params": params}))
        while True:
            message = self._message()
            if message.get("id") == self.next_id:
                if "error" in message:
                    raise RuntimeError(f"{method}: {message['error']}")
                return message.get("result", {})

    def evaluate(self, expression):
        result = self.call(
            "Runtime.evaluate", expression=expression, returnByValue=True, awaitPromise=True
        )
        return result.get("result", {}).get("value")

    def picture(self, path):
        data = self.call("Page.captureScreenshot", format="png")["data"]
        with open(path, "wb") as file:
            file.write(base64.b64decode(data))
        print("wrote", path)

    def wait_for(self, expression, seconds=40):
        deadline = time.time() + seconds
        while time.time() < deadline:
            if self.evaluate(expression):
                return True
            time.sleep(0.5)
        return False

    def type_into(self, index, text):
        self.evaluate(f"document.querySelectorAll('input')[{index}].focus()")
        self.call("Input.insertText", text=text)

    def press_enter(self):
        for kind in ("keyDown", "keyUp"):
            self.call(
                "Input.dispatchKeyEvent",
                type=kind,
                key="Enter",
                code="Enter",
                windowsVirtualKeyCode=13,
                text="\r" if kind == "keyDown" else "",
            )


CLICK_TEXT = """(text => {
  const all = [...document.querySelectorAll('button, a, [role=button], [aria-label]')];
  const hit = all.find(node => (node.innerText || '').trim() === text)
    || all.find(node => (node.getAttribute('aria-label') || '').includes(text));
  if (hit) hit.click();
  return Boolean(hit);
})"""


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--username", required=True)
    parser.add_argument("--password", required=True)
    parser.add_argument("--community", required=True)
    parser.add_argument("--server", help="Optional server address for a fresh profile using 'Sign in to a server'")
    options = parser.parse_args()
    os.makedirs(options.out, exist_ok=True)

    deadline = time.time() + 60
    while True:
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{options.port}/json", timeout=5) as reply:
                pages = [page for page in json.load(reply) if page.get("type") == "page"]
            if pages:
                break
        except OSError:
            pass
        if time.time() > deadline:
            sys.exit("no page answered on the DevTools port")
        time.sleep(1)
    page = Page(pages[0]["webSocketDebuggerUrl"])
    print("page", pages[0].get("url"))

    click = lambda text: page.evaluate(f"{CLICK_TEXT}({json.dumps(text)})")
    if not page.wait_for(
        "document.body && (document.body.innerText.includes('Sign in to a server') || document.body.innerText.includes('Sign in again'))"
    ):
        page.picture(os.path.join(options.out, "0-stuck.png"))
        sys.exit("the start screen did not appear")
    page.picture(os.path.join(options.out, "1-sign-in.png"))
    if options.server:
        click("Sign in to a server")
        page.wait_for("document.querySelectorAll('input').length >= 1")
        page.type_into(0, options.server)
        click("Continue")
        page.wait_for("document.querySelectorAll('input').length >= 2")
        page.type_into(0, options.username)
        page.type_into(1, options.password)
        click("Sign in")
    else:
        click("Sign in again")
        page.wait_for("document.querySelectorAll('input').length >= 2")
        page.type_into(0, options.username)
        page.type_into(1, options.password)
        page.press_enter()
    if not page.wait_for(
        f"Boolean(document.querySelector('[aria-label*={json.dumps(options.community)}]'))"
    ):
        page.picture(os.path.join(options.out, "0-stuck.png"))
        sys.exit("the community did not appear after sign-in")
    time.sleep(2)
    page.picture(os.path.join(options.out, "2-home.png"))
    click(options.community)
    page.wait_for("document.title.includes('#')")
    time.sleep(4)
    page.picture(os.path.join(options.out, "3-community.png"))
    with open(os.path.join(options.out, "text.txt"), "w", encoding="utf-8") as file:
        file.write(f"{page.evaluate('document.title')}\n{page.evaluate('location.href')}\n\n")
        file.write(page.evaluate("document.body.innerText") or "")
    print("title", page.evaluate("document.title"))


if __name__ == "__main__":
    main()
