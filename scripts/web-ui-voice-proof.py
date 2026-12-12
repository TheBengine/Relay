#!/usr/bin/env python3
"""One short voice check of a running relay-web window over DevTools.

For test runs only, after scripts/web-ui-proof.py has signed in (same port).
Opens the community, joins a voice room, mutes and unmutes, opens Relay's
share picker (optionally goes live for a few seconds), leaves. Writes
pictures (never while a screen is shared) and voice.txt with what each step
saw. Standard library only.

    python scripts/web-ui-voice-proof.py --port 9343 --out shots \
        --community "Voice Test" --room Lounge [--share]
"""

import argparse
import json
import os
import sys
import time
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from importlib import import_module

proof = import_module("web-ui-proof")

CLICK_LABEL = """(text => {
  const all = [...document.querySelectorAll('button, a, [role=button], [role=menuitem], [aria-label]')];
  const hit = all.find(node => (node.getAttribute('aria-label') || '') === text)
    || all.find(node => (node.innerText || '').trim() === text)
    || all.find(node => (node.getAttribute('aria-label') || '').includes(text));
  if (hit) hit.click();
  return Boolean(hit);
})"""

# Relay's connection line only shows in a connected Relay call.
CONNECTION_LINE = "Boolean(document.querySelector('[data-flx^=\"relay.call.connection-line\"]'))"

HAS_TEXT = "(text => document.body && document.body.innerText.includes(text))"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--community", required=True)
    parser.add_argument("--room", default="Lounge")
    parser.add_argument("--share", action="store_true", help="go live on the first screen for 4 s")
    options = parser.parse_args()
    os.makedirs(options.out, exist_ok=True)

    with urllib.request.urlopen(f"http://127.0.0.1:{options.port}/json", timeout=5) as reply:
        pages = [page for page in json.load(reply) if page.get("type") == "page"]
    page = proof.Page(pages[0]["webSocketDebuggerUrl"])
    log = open(os.path.join(options.out, "voice.txt"), "w", encoding="utf-8")

    def note(step, ok, extra=""):
        line = f"{step}: {'ok' if ok else 'NOT SEEN'} {extra}".rstrip()
        print(line)
        log.write(line + "\n")
        log.flush()

    # English and Danish (this PC's language) for Fluxer's own labels.
    danish = {
        "Join voice channel": "Deltag i talekanal",
        "Mute": "Slå mikrofonen fra",
        "Unmute": "Slå mikrofonen til",
        "Share your screen": "Del din skærm",
        "Disconnect": "Afbryd",
    }

    def click(text):
        for label in (text, danish.get(text)):
            if label and page.evaluate(f"{CLICK_LABEL}({json.dumps(label)})"):
                return True
        return False

    def seen(text, seconds=15):
        labels = [label for label in (text, danish.get(text)) if label]
        return page.wait_for(
            f"{json.dumps(labels)}.some(label => {HAS_TEXT}(label))", seconds
        )

    # Collect what the page logs (errors from the voice code show here).
    page.call("Runtime.enable")
    page.evaluate(
        "window.__voiceProofErrors = [];"
        "window.addEventListener('error', e => window.__voiceProofErrors.push(String(e.message)));"
        "window.addEventListener('unhandledrejection', e => window.__voiceProofErrors.push(String(e.reason)));"
    )

    note("open community", click(options.community))
    time.sleep(3)
    note("open room", click(options.room))
    time.sleep(2)
    # Fluxer joins on the room click when it can; otherwise press its button.
    if not page.wait_for(CONNECTION_LINE, 3):
        note("join button", click("Join voice channel"))
    connected = page.wait_for(CONNECTION_LINE, 30)
    note("connected", connected)
    time.sleep(3)
    page.picture(os.path.join(options.out, "v1-in-call.png"))
    note("mute", click("Mute"))
    time.sleep(1)
    note("unmute", click("Unmute"))
    time.sleep(1)
    page.picture(os.path.join(options.out, "v2-after-mute.png"))

    note("share button", click("Share your screen"))
    picker = page.wait_for("Boolean(document.querySelector('[data-flx=\"relay.share-picker.root\"]'))", 10)
    note("Relay picker open", picker)
    if picker:
        time.sleep(2)
        page.picture(os.path.join(options.out, "v3-picker.png"))
        if options.share:
            click("Screens")
            time.sleep(1)
            page.evaluate(
                "(() => { const card = document.querySelector('[data-flx^=\"relay.share-picker\"] [role=button], [data-flx*=\"picker-grid\"] button'); if (card) card.click(); return Boolean(card); })()"
            )
            note("go live", click("Go Live"))
            time.sleep(4)
            note("stop streaming", click("Stop streaming"))
            time.sleep(2)
        else:
            page.call("Input.dispatchKeyEvent", type="keyDown", key="Escape", code="Escape", windowsVirtualKeyCode=27)
            page.call("Input.dispatchKeyEvent", type="keyUp", key="Escape", code="Escape", windowsVirtualKeyCode=27)
            time.sleep(1)

    note("leave", click("Disconnect"))
    time.sleep(3)
    page.picture(os.path.join(options.out, "v4-left.png"))
    errors = page.evaluate("window.__voiceProofErrors") or []
    note("page errors", not errors, json.dumps(errors)[:2000])
    log.write("\n--- page text ---\n")
    log.write(page.evaluate("document.body.innerText") or "")
    log.close()


if __name__ == "__main__":
    main()
