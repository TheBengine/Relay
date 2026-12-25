"""Drives the TEST Relay in this folder, for one side of a call between two PCs.

  python\\python.exe -I tools\\drive.py devices        lists microphones and speakers; opens nothing
  ... start MIC SPEAKER                            opens the window with these two (part of a name is enough)
  ... invite FILE                                  joins with an invite-A.json or invite-B.json (makes the test person the first time)
  ... join "ROOM"                                  joins a voice room
  ... window [still]                               opens a harmless window to share; close it with: window close
  ... share ["TITLE"]                              shares the window with this title (else the harmless one)
  ... unshare                                      ends the share
  ... text                                         what the window says
  ... shot NAME                                    picture in shots\\NAME.png
  ... click "TEXT" [last]                          clicks the button, link or label with this text
  ... fill CSS "TEXT"                              writes in a field, e.g. input:not([type=password])
  ... say "TEXT"                                   writes a message in the open channel
  ... key Enter|Escape                             presses a key
  ... watch SECONDS                                one line per change of the call, for joins and leaves
  ... log [LINES]                                  the end of Relay's own log
  ... stop                                         closes the window as a person would

A RELAY_IROH_... variable set before "start" reaches the test Relay; every other RELAY_ variable is left out.

Own profile in profile\\ next to this folder's Relay. The installed Relay, its data and
its settings are never read or changed. Nothing is installed; delete the folder to remove it.
"""
import ctypes, importlib.util, json, os, pathlib, re, subprocess, sys, time, urllib.request
from ctypes import wintypes as wt
ROOT = pathlib.Path(__file__).resolve().parents[1]; PROFILE = ROOT / 'profile'; STATE = ROOT / 'running.json'; SHOTS = ROOT / 'shots'
sys.path.insert(0, str(ROOT / 'tools'))
spec = importlib.util.spec_from_file_location('test_web_ui', ROOT / 'tools' / 'test-web-ui.py'); ui = importlib.util.module_from_spec(spec); spec.loader.exec_module(ui)

def devices(kind):
    """The names Windows and Relay use, e.g. "Microphone (Razer Seiren V3 Mini)". Active devices only; read from the registry."""
    import winreg as w
    base, found = rf'SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\{kind}', []
    with w.OpenKey(w.HKEY_LOCAL_MACHINE, base) as top:
        for i in range(w.QueryInfoKey(top)[0]):
            name = w.EnumKey(top, i)
            with w.OpenKey(top, name) as d:
                if w.QueryValueEx(d, 'DeviceState')[0] != 1: continue
            with w.OpenKey(top, name + r'\Properties') as p:
                try: found.append(f"{w.QueryValueEx(p, '{a45c254e-df1c-4efd-8020-67d146a850e0},2')[0]} ({w.QueryValueEx(p, '{b3f8fa53-0004-438e-9003-51a46e139bfc},6')[0]})")
                except OSError: pass
    return found
def pick(kind, part):
    hits = [n for n in devices(kind) if part.lower() in n.lower()]
    if len(hits) != 1: sys.exit(f'"{part}" fits {len(hits)} of: ' + ' | '.join(devices(kind)))
    return hits[0]
def start(mic='', speaker=''):
    if STATE.exists() and answers(): sys.exit('It runs already.')
    for part in ('config', 'encryption', 'server-data'): (PROFILE / part).mkdir(parents=True, exist_ok=True)
    prefs = PROFILE / 'config' / 'preferences.json'
    if mic and speaker: prefs.write_text(json.dumps({'username': 'test', 'close_to_tray': False, 'audio': {'input_device': pick('Capture', mic), 'output_device': pick('Render', speaker)}}))
    elif not prefs.exists(): sys.exit('Name a microphone and a speaker; see: devices')
    port = ui.free_port(); env = {k: v for k, v in os.environ.items() if not k.upper().startswith('RELAY_') or k.upper().startswith('RELAY_IROH_')}
    env.update(RELAY_PROFILE_DIR=str(PROFILE), RELAY_CONFIG_DIR=str(PROFILE / 'config'), RELAY_CRYPTO_DIR=str(PROFILE / 'encryption'),
               RELAY_SERVER_DATA_DIR=str(PROFILE / 'server-data'), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f'--remote-debugging-port={port} --lang=en-GB')
    p = subprocess.Popen([str(ROOT / 'Relay' / 'dist' / 'relay.exe')], cwd=str(ROOT / 'Relay'), env=env, creationflags=0x08000000 | 0x200,
                         stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, close_fds=True)
    STATE.write_text(json.dumps({'port': port, 'pid': p.pid})); end = time.time() + 60
    while time.time() < end and not answers(): time.sleep(0.5)
    print('running, pid', p.pid) if answers() else sys.exit('The window did not answer within 60 seconds.')

def answers():
    try: return page_address() is not None
    except (OSError, ValueError): return False
def page_address():
    port = json.loads(STATE.read_text())['port']
    listed = json.load(urllib.request.urlopen(f'http://127.0.0.1:{port}/json', timeout=3))
    return next((p['webSocketDebuggerUrl'] for p in listed if p.get('type') == 'page' and 'relay' in p.get('url', '')), None)

def stop():
    pid = json.loads(STATE.read_text())['pid']; u = ctypes.WinDLL('user32'); proto = ctypes.WINFUNCTYPE(ctypes.c_bool, wt.HWND, wt.LPARAM); done = []
    u.PostMessageW.argtypes = [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM]
    def visit(h, _):
        owner = wt.DWORD(); u.GetWindowThreadProcessId(h, ctypes.byref(owner)); t = ctypes.create_unicode_buffer(64); u.GetWindowTextW(h, t, 64)
        if owner.value == pid and t.value == 'Relay' and u.IsWindowVisible(h): u.PostMessageW(h, 0x10, 0, 0); done.append(h)
        return True
    u.EnumWindows(proto(visit), 0); end = time.time() + 30
    if not done: sys.exit('No window of the test Relay was found.')
    while time.time() < end and answers(): time.sleep(0.5)
    print('closed' if not answers() else 'STILL RUNNING after 30 s')

def main():
    sys.stdout.reconfigure(encoding='utf-8'); a = sys.argv[1:]
    if not a: sys.exit(__doc__)
    what, rest = a[0], a[1:]
    if what == 'devices': print('Microphones:\n  ' + '\n  '.join(devices('Capture')) + '\nSpeakers:\n  ' + '\n  '.join(devices('Render'))); return
    if what == 'start': return start(*rest)
    if what == 'window':
        u = ctypes.WinDLL('user32'); u.FindWindowW.restype = wt.HWND; h = u.FindWindowW('RelayTestWindow', None)
        if h: u.PostMessageW.argtypes = [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM]; u.PostMessageW(h, 0x10, 0, 0); time.sleep(0.5)
        if rest[:1] != ['close']: subprocess.Popen([sys.executable, '-I', str(ROOT / 'tools' / 'test-window.py'), *rest], creationflags=0x08000000, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); time.sleep(1)
        print('done'); return
    if what == 'stop': return stop()
    if what == 'log':
        f = PROFILE / 'logs' / 'relay.log'; print('\n'.join(f.read_text(encoding='utf-8', errors='replace').splitlines()[-int(rest[0] if rest else 40):])); return
    page = ui.proof.Page(page_address()); SHOTS.mkdir(exist_ok=True); w = ui.Walk(page, str(SHOTS))
    if what == 'invite':
        who = json.loads(pathlib.Path(rest[0]).read_text(encoding='utf-8')); w.see('Sign in to a server', 60); new = not (PROFILE / 'joined').exists()
        w.click('Join with an invitation'); w.until('the invitation field', lambda: page.evaluate("Boolean(document.querySelector('[role=dialog] input, [role=dialog] textarea'))"))
        page.evaluate("document.querySelector('[role=dialog] input, [role=dialog] textarea').focus()"); page.call('Input.insertText', text=who['link'])
        time.sleep(1); w.click('Join server', last=True)
        w.until('the account step', lambda: w.has('Join with only a name') or w.has('Your name') or w.has('Username'), 60)
        w.try_click('Use an account instead'); w.until('the password field', lambda: page.evaluate("Boolean(document.querySelector('input[type=password]'))"))
        inside, end = (lambda: page.evaluate("location.pathname.startsWith('/channels')")), time.time() + 20
        def fill():
            w.write('input:not([type=password]):not([type=checkbox])', who['user']); w.write('input[type=password]', '-'); time.sleep(0.3); w.write('input[type=password]', who['password'])  # '-': a changed text is sent again
        if new:
            fill(); time.sleep(1); w.click('Create account and join', last=True)
            while time.time() < end and not w.quietly(inside): time.sleep(0.3)
        if not w.quietly(inside): w.click('I already have an account here'); time.sleep(1); fill()  # made on an earlier start
        for _ in range(4):
            if w.quietly(inside): break
            time.sleep(1); w.try_click('Sign in', last=True); end = time.time() + 12
            while time.time() < end and not w.quietly(inside): time.sleep(0.3)
        w.until('the sign-in', inside, 60); (PROFILE / 'joined').write_text('')
        w.until('the community', lambda: page.evaluate("Boolean(document.querySelector('[aria-label*=\"Opkaldstest\"]'))")); time.sleep(1); w.try_click('Accept and continue')
        page.evaluate("document.querySelector('[aria-label*=\"Opkaldstest\"]').click()")
        w.until('the text field', lambda: page.evaluate("Boolean(document.querySelector('[contenteditable=true][role=textbox]'))")); print('joined')
    elif what == 'share':
        title = rest[0] if rest else 'Relay testvindue'; w.click('Share your screen')
        w.until('the share picker', lambda: page.evaluate("Boolean(document.querySelector('[data-flx=\"relay.share-picker.root\"]'))")); w.try_click('Windows'); time.sleep(1.5); w.click(title); time.sleep(1); w.try_click('Go Live'); time.sleep(4); print('sharing' if w.has('Stop streaming') or page.evaluate("Boolean(document.querySelector('[aria-label*=\"Stop\"]'))") else 'NOT sure it shares: take a shot')
    elif what == 'unshare': w.click('Stop streaming'); print('stopped')
    elif what == 'join':
        w.click(rest[0]); w.until('the call', lambda: w.has('In voice chat') or (w.try_click('Skip') and False), 60); print('in the call')
    elif what == 'text': print(page.evaluate('document.body.innerText'))
    elif what == 'shot':
        name = re.sub(r'[^\w-]', '_', rest[0]); page.picture(str(SHOTS / f'{name}.png')); print(SHOTS / f'{name}.png')
    elif what == 'click': w.click(rest[0], last='last' in rest[1:], seconds=10); print('clicked')
    elif what == 'fill':
        find = f"[...document.querySelectorAll({json.dumps(rest[0])})].pop()"
        if not page.evaluate(f"(f => {{ f?.focus(); f?.select?.(); return Boolean(f); }})({find})"): sys.exit('no such field')
        page.call('Input.insertText', text=rest[1]); print('written')
    elif what == 'say':
        if not page.evaluate("(f => { f?.focus(); return Boolean(f); })(document.querySelector('[contenteditable=true][role=textbox]'))"): sys.exit('no channel is open')
        page.call('Input.insertText', text=rest[0]); w.key('Enter', 13); print('sent')
    elif what == 'key': w.key(rest[0], {'Enter': 13, 'Escape': 27, 'Tab': 9}[rest[0]]); print('pressed')
    elif what == 'watch':
        # In the call or not, and the pictures that play. Times are this PC's clock.
        end, last = time.time() + float(rest[0]), None
        while time.time() < end:
            now = page.evaluate("JSON.stringify({in_call: document.body.innerText.includes('In voice chat'), reconnecting: /reconnecting/i.test(document.body.innerText), pictures: [...document.querySelectorAll('video,canvas')].filter(v => v.getBoundingClientRect().width > 60).length})")
            if now != last: print(time.strftime('%H:%M:%S'), now, flush=True); last = now
            time.sleep(0.25)
    else: sys.exit(__doc__)
main()
