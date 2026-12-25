"""Real keys, mouse, clipboard, file dialog and dragging through Windows, for try-window.py.

Nothing here goes through the page's tools: Windows gets the input as from a keyboard and a mouse, and the
page is only asked what became of it. Keys are named by their place (scan codes of a Danish keyboard), so
that Windows' own keyboard layout makes the letters.
"""
import ctypes
import json
import os
import pathlib
import struct
import subprocess
import time
import zlib
from ctypes import wintypes

user = ctypes.WinDLL("user32", use_last_error=True)
DANISH = 0x0406
SHIFT, CTRL, ALT, ALTGR, WIN = 0x2A, 0x1D, 0x38, 0xE038, 0xE05B
ENTER, ESCAPE, BACKSPACE, TAB, SPACE = 0x1C, 0x01, 0x0E, 0x0F, 0x39
UP, HOME, END = 0xE048, 0xE047, 0xE04F
# Where the letters are on a Danish keyboard; what is not here is typed by no step.
PLACES = {letter: 0x10 + at for at, letter in enumerate("qwertyuiop")} | {letter: 0x1E + at for at, letter in enumerate("asdfghjkl")}
PLACES |= {letter: 0x2C + at for at, letter in enumerate("zxcvbnm")} | {number: 0x02 + at for at, number in enumerate("1234567890")}
PLACES |= {"å": 0x1A, "æ": 0x27, "ø": 0x28, ",": 0x33, ".": 0x34, "-": 0x35, " ": SPACE}
ACUTE, UMLAUT = 0x0D, 0x1B  # Dead keys: ´ (with Shift `) and ¨ (with Shift ^, with AltGr ~).


class KeyInput(ctypes.Structure):
    _fields_ = [("vk", wintypes.WORD), ("scan", wintypes.WORD), ("flags", wintypes.DWORD), ("time", wintypes.DWORD),
                ("extra", ctypes.c_size_t)]


class MouseInput(ctypes.Structure):
    _fields_ = [("x", wintypes.LONG), ("y", wintypes.LONG), ("data", wintypes.DWORD), ("flags", wintypes.DWORD),
                ("time", wintypes.DWORD), ("extra", ctypes.c_size_t)]


class Either(ctypes.Union):
    _fields_ = [("key", KeyInput), ("mouse", MouseInput)]


class Input(ctypes.Structure):
    _fields_ = [("kind", wintypes.DWORD), ("of", Either)]


class ThreadInfo(ctypes.Structure):
    _fields_ = [("size", wintypes.DWORD), ("flags", wintypes.DWORD)] + [
        (name, wintypes.HWND) for name in ("active", "focus", "capture", "menu", "move", "caret")] + [("rect", wintypes.RECT)]


user.SendInput.argtypes = [wintypes.UINT, ctypes.POINTER(Input), ctypes.c_int]
user.LoadKeyboardLayoutW.restype = wintypes.HKL
user.LoadKeyboardLayoutW.argtypes = [wintypes.LPCWSTR, wintypes.UINT]
user.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
user.GetForegroundWindow.restype = wintypes.HWND
user.GetKeyboardLayout.restype = wintypes.HKL
user.SetWindowPos.argtypes = [wintypes.HWND, wintypes.HWND] + [ctypes.c_int] * 4 + [wintypes.UINT]
VISIT = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)


def send(*inputs):
    sent = user.SendInput(len(inputs), (Input * len(inputs))(*inputs), ctypes.sizeof(Input))
    if sent != len(inputs):
        raise RuntimeError(f"Windows took {sent} of {len(inputs)} inputs: {ctypes.get_last_error()}")


def key_input(place, up):
    flags = 0x8 | (0x2 if up else 0) | (0x1 if place > 0xFF else 0)
    return Input(1, Either(key=KeyInput(0, place & 0xFF, flags, 0, 0)))


def press(place, *held):
    """One key, with others held down."""
    for one in held:
        send(key_input(one, False))
    send(key_input(place, False))
    time.sleep(0.02)
    send(key_input(place, True))
    for one in reversed(held):
        send(key_input(one, True))
    if ALTGR in held:  # Windows adds a Ctrl to AltGr; it must not stay down.
        send(key_input(CTRL, True))
    time.sleep(0.04)


def write(text):
    for letter in text:
        press(PLACES[letter.lower()], *([SHIFT] if letter != letter.lower() else []))


def unicode(text):
    """Letters without keys, for a field of Windows itself."""
    for letter in text:
        for up in (0, 2):
            send(Input(1, Either(key=KeyInput(0, ord(letter), 0x4 | up, 0, 0))))
        time.sleep(0.005)


def move(x, y):
    wide, high = user.GetSystemMetrics(0), user.GetSystemMetrics(1)
    send(Input(0, Either(mouse=MouseInput(round(x * 65535 / (wide - 1)), round(y * 65535 / (high - 1)), 0, 0x8001, 0, 0))))
    time.sleep(0.03)


def button(down):
    send(Input(0, Either(mouse=MouseInput(0, 0, 0, 0x2 if down else 0x4, 0, 0))))
    time.sleep(0.05)


def class_of(window):
    name = ctypes.create_unicode_buffer(256)
    user.GetClassNameW(wintypes.HWND(window), name, 256)
    return name.value


def title_of(window):
    name = ctypes.create_unicode_buffer(512)
    user.GetWindowTextW(wintypes.HWND(window), name, 512)
    return name.value


def children(window=None):
    found = []
    visit = VISIT(lambda child, _: found.append(child) or True)
    user.EnumChildWindows(wintypes.HWND(window), visit, 0) if window else user.EnumWindows(visit, 0)
    return found


def rect_of(window):
    rect = wintypes.RECT()
    user.GetWindowRect(wintypes.HWND(window), ctypes.byref(rect))
    return rect


class Hands:
    """The window of Relay, for a person's hands."""

    def __init__(self, steps):
        self.steps, self.page = steps, steps.page
        shown = [w for w in children() if user.IsWindowVisible(wintypes.HWND(w)) and title_of(w) == "Relay"]
        if not shown:
            raise RuntimeError("no window called Relay")
        self.window = shown[0]
        user.SetWindowPos(self.window, wintypes.HWND(-1), 0, 0, 0, 0, 0x41)  # Above everything, all of it on the screen.
        time.sleep(0.5)
        surfaces = [w for w in children(self.window) if class_of(w) == "Chrome_RenderWidgetHostHWND"]
        self.surface = surfaces[0] if surfaces else self.window
        self.origin = None
        self.page.evaluate("""window.__hands || (window.__hands = [], ['keydown', 'mousedown', 'beforeinput'].forEach(kind => window.addEventListener(kind, e => __hands.push(
            kind === 'mousedown' ? `click(${e.composedPath()[0].tagName})` : kind === 'beforeinput' ? `<${e.inputType}>`
            : (e.ctrlKey ? 'C-' : '') + (e.altKey ? 'A-' : '') + (e.shiftKey ? 'S-' : '') + (e.isComposing ? 'composing-' : '') + e.key), true))), 0""")

    def said(self):
        """What has the keyboard, for the log."""
        front = user.GetForegroundWindow()
        info = ThreadInfo(size=ctypes.sizeof(ThreadInfo))
        user.GetGUIThreadInfo(user.GetWindowThreadProcessId(wintypes.HWND(front), None), ctypes.byref(info))
        focus = self.page.evaluate("document.hasFocus() + ' ' + (document.activeElement?.getAttribute('aria-label') || document.activeElement?.tagName)")
        down = [name for name, key in (("Shift", 0x10), ("Ctrl", 0x11), ("Alt", 0x12), ("Win", 0x5B), ("mouse", 0x01)) if user.GetAsyncKeyState(key) & 0x8000]
        seen = self.page.evaluate("(window.__hands || []).slice(-14).join(' ')")
        return f"held: {down}, the page saw: {seen}, front: {class_of(front)} '{title_of(front)}', keys go to {class_of(info.focus or 0)}, page: {focus}"

    def spot(self, expression):
        """The middle of an element of the page, on the screen."""
        found = self.page.evaluate(f"(e => {{ const b = e.getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2, devicePixelRatio]; }})({expression})")
        if not found:
            raise RuntimeError(f"not on the page: {expression}")
        if not self.origin:  # Where the page begins on the screen, from where it sees the mouse.
            rect = rect_of(self.surface)
            x, y = (rect.left + rect.right) // 2, (max(rect.top, 0) + 700) // 2
            self.page.evaluate("window.addEventListener('mousemove', e => window.__mouse = [e.clientX, e.clientY], true), 0")
            move(x - 30, y), move(x, y)
            self.steps.until("the page to see the mouse", lambda: self.page.evaluate("Boolean(window.__mouse)"), 5)
            time.sleep(0.3)
            seen = self.page.evaluate("window.__mouse")
            self.origin = x - seen[0] * found[2], y - seen[1] * found[2]
            print(f"   the page begins at {self.origin}; {class_of(self.surface)} at {rect.left}, {rect.top}, {rect.right}, {rect.bottom}; the screen {user.GetSystemMetrics(0)} x {user.GetSystemMetrics(1)}; the page "
                  f"{self.page.evaluate('innerWidth + ` x ` + innerHeight')}")
        x, y = self.origin[0] + found[0] * found[2], self.origin[1] + found[1] * found[2]
        if not (0 <= x < user.GetSystemMetrics(0) and 0 <= y < user.GetSystemMetrics(1)):
            raise RuntimeError(f"outside the screen: {x}, {y}")
        return x, y

    def click(self, expression):
        move(*self.spot(expression))
        button(True)
        button(False)
        time.sleep(0.2)

    def danish(self):
        """The keyboard as on a Danish PC."""
        layout = user.LoadKeyboardLayoutW(f"{DANISH:08x}", 0x1 | 0x80)
        info = ThreadInfo(size=ctypes.sizeof(ThreadInfo))
        user.GetGUIThreadInfo(user.GetWindowThreadProcessId(user.GetForegroundWindow(), None), ctypes.byref(info))
        for window in {self.window, self.surface, info.focus, user.GetForegroundWindow()} - {None}:
            user.PostMessageW(window, 0x50, 0, layout or 0)
        time.sleep(0.5)
        got = user.GetKeyboardLayout(user.GetWindowThreadProcessId(wintypes.HWND(self.surface), None)) or 0
        print(f"   keyboard: {got & 0xFFFF:#06x}; {self.said()}")


def powershell(script, wait=True):
    command = ["powershell", "-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-Command", script]
    if not wait:
        return subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, creationflags=0x08000000, text=True)
    done = subprocess.run(command, capture_output=True, text=True, timeout=60, creationflags=0x08000000)
    if done.returncode:
        raise RuntimeError(done.stderr[:600])
    return done.stdout


def png(path, colour):
    """A small picture without any library."""
    row = b"\0" + bytes(colour) * 40
    part = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", 40, 30, 8, 2, 0, 0, 0))
                     + part(b"IDAT", zlib.compress(row * 30)) + part(b"IEND", b""))


def walk(steps, server, folder, editor):
    page = steps.page
    hands = Hands(steps)
    folder = pathlib.Path(folder)
    words = lambda: (page.evaluate(f"{editor}?.innerText") or "").strip("\n\ufeff")
    waiting = lambda: page.evaluate("document.querySelectorAll('[data-flx=\"channel.channel-attachment-area.channel-attachment-area\"] li').length") or 0

    def empty():
        hands.click(editor)
        press(PLACES["a"], CTRL)
        press(BACKSPACE)
        time.sleep(0.3)
        steps.until(f"an empty field; {hands.said()}", lambda: not words().strip(), 5)

    def reads(wanted):
        steps.until(f"the field to read {wanted!r}; it reads {words()!r}; {hands.said()}", lambda: words() == wanted, 5)

    def arrives(what):
        steps.until(f"{what} on the server; the field reads {words()!r}, {waiting()} files wait, {hands.said()}", lambda: server.heard(json.dumps(what)[1:-1]), 20)

    def to_general():
        steps.click("general")
        steps.until("the field of general", lambda: "general" in (page.evaluate(f"{editor}?.getAttribute('aria-label')") or ""), 10)
        time.sleep(0.5)

    to_general()
    with steps.step("hands-danish"):
        hands.click(editor)
        hands.danish()
        empty()
        write("Blåbær på Ærø, ÆØÅ.")
        reads("Blåbær på Ærø, ÆØÅ.")
        press(ENTER)
        arrives("Ærø")

    with steps.step("hands-dead-keys"):
        empty()
        press(ACUTE), write("e")
        press(ACUTE, SHIFT), write("a")
        press(UMLAUT), write("u")
        press(UMLAUT, SHIFT), write("o")
        reads("éàüô")

    with steps.step("hands-shortcuts"):
        empty()
        write("fed")
        press(PLACES["a"], CTRL)
        press(PLACES["b"], CTRL)
        reads("**fed**")
        press(PLACES["z"], CTRL)
        reads("fed")
        press(PLACES["a"], CTRL)
        press(PLACES["x"], CTRL)
        reads("")
        press(PLACES["v"], CTRL)
        press(PLACES["v"], CTRL)
        reads("fedfed")

    with steps.step("hands-switcher"):
        press(PLACES["k"], CTRL)
        steps.until("a dialog", lambda: page.evaluate("Boolean(document.querySelector('[role=dialog] input'))"), 5)
        write("planning")
        time.sleep(0.8)
        press(ENTER)
        steps.until("the other channel", lambda: "planning" in (page.evaluate(f"{editor}?.getAttribute('aria-label')") or ""), 5)

    to_general()
    picked, dragged = folder / "picked file æøå.png", folder / "dragged.png"
    png(picked, (200, 40, 40)), png(dragged, (40, 160, 60))

    with steps.step("hands-paste-picture"):
        empty()
        powershell("Add-Type -AssemblyName System.Windows.Forms, System.Drawing;"
                   f"[Windows.Forms.Clipboard]::SetImage([Drawing.Image]::FromFile('{dragged}'))")
        press(PLACES["v"], CTRL)
        steps.until(f"the picture above the field; {hands.said()}", lambda: waiting() == 1, 8)
        write("pasted")
        press(ENTER)
        arrives("pasted")
        steps.until("the picture to be sent", lambda: waiting() == 0, 15)

    with steps.step("hands-choose-file"):
        hands.click("document.querySelector('[aria-label=\"Open menu\"]')")
        time.sleep(0.5)
        print("   menu:", page.evaluate("[...document.querySelectorAll('[role=menuitem]')].map(e => e.innerText.trim()).join(' / ')"))
        hands.click("[...document.querySelectorAll('[role=menuitem]')].find(e => e.innerText.trim() === 'Upload file')")
        dialog = lambda: next((w for w in children() if class_of(w) == "#32770" and user.IsWindowVisible(wintypes.HWND(w))), None)
        steps.until("Windows' window for choosing a file", dialog, 10)
        # It is visible before it has the keyboard, on a busy machine by more than a second.
        steps.until("the keyboard to be in that window", lambda: "front: #32770" in hands.said() and "keys go to Edit" in hands.said(), 20)
        time.sleep(1)
        print(f"   {hands.said()}")
        unicode(str(picked))
        press(ENTER)
        steps.until("the file above the field", lambda: waiting() == 1, 10)
        hands.click(editor)
        press(ENTER)
        arrives("picked")

    with steps.step("hands-drag-file"):
        # A small window of its own that lets go of a file, as the Explorer does.
        source = powershell(f"""
            Add-Type -AssemblyName System.Windows.Forms, System.Drawing
            $form = New-Object Windows.Forms.Form -Property @{{Text='Drag from here'; TopMost=$true; StartPosition='Manual'; ShowInTaskbar=$false}}
            $form.Location = New-Object Drawing.Point 1700, 400
            $form.Size = New-Object Drawing.Size 200, 120
            $form.Add_MouseDown({{ $data = New-Object Windows.Forms.DataObject 'FileDrop', ([string[]]@('{dragged}')); Write-Output "dropped as $($form.DoDragDrop($data, 'Copy'))"; $form.Close() }})
            [void]$form.ShowDialog()""", wait=False)
        try:
            find = lambda: next((w for w in children() if title_of(w) == "Drag from here" and user.IsWindowVisible(wintypes.HWND(w))), None)
            steps.until("the window to drag from", find, 20)
            time.sleep(0.5)
            rect, (x, y) = rect_of(find()), hands.spot(editor)
            move((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2 + 10)
            button(True)
            from_x, from_y = (rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2 + 10
            for part in range(1, 21):
                move(from_x + (x - from_x) * part / 20, from_y + (y - 120 - from_y) * part / 20)
            time.sleep(0.8)
            shown = page.evaluate("[...document.querySelectorAll('[data-flx*=\"drop\"]')].map(e => e.innerText.trim()).filter(Boolean).join(' / ').slice(0, 200)")
            print(f"   while it is held over the window: {shown!r}")
            button(False)
            steps.until("the file above the field", lambda: waiting() == 1, 8)
            hands.click(editor)
            press(ENTER)
            arrives("dragged")
        finally:
            button(False)
            time.sleep(0.5)
            source.kill()
            print("   the source says:", (source.communicate()[0] or "").strip()[:300])

    with steps.step("hands-altgr"):  # Ctrl and Alt together for the page; no shortcut may take them.
        empty()
        for number in "2378904":
            press(PLACES[number], ALTGR)
        press(UMLAUT, ALTGR), write("n")
        press(UMLAUT, ALTGR), press(SPACE)
        reads("@£{[]}$ñ~")

    with steps.step("hands-emoji-panel"):  # Windows' own, opened with the Windows key and the full stop.
        empty()
        # The first time on a machine it takes many seconds, so it is opened and closed once before.
        press(PLACES["."], WIN)
        time.sleep(9)
        press(ESCAPE)
        time.sleep(1.5)
        hands.click(editor)
        press(PLACES["."], WIN)
        time.sleep(5)
        write("smile")
        time.sleep(2.5)
        print(f"   while searching the field reads {words()!r}; {hands.said()}")
        press(ENTER)
        time.sleep(1.2)
        print(f"   after Enter {words()!r}")
        press(ESCAPE)
        time.sleep(0.8)
        got = words()
        print(f"   when the panel is closed {got!r}; {hands.said()}")
        if not got or got.isascii():
            print("   NO EMOJI: GitHub's machine gives none, in the present window neither")

    # Last, because the first Tab brings the window about keyboard mode.
    with steps.step("hands-tab"):
        hands.click(editor)
        for held in ((), (), (), (SHIFT,), (SHIFT,)):
            press(TAB, *held)
            time.sleep(0.6)
            print(f"   {'Shift and ' if held else ''}Tab: {hands.said()}")
        press(ESCAPE)
        time.sleep(0.6)
        print(f"   Escape: {hands.said()}; keyboard mode told: {steps.has('Keyboard mode')}")
