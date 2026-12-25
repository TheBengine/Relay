#!/usr/bin/env python3
"""A real update: the published older Relay hosts a server and is replaced by this source's.

    python scripts/test-real-update.py run --old previous --compiler ISCC.exe --out shots

For a Windows PC without Relay on it, such as GitHub's: it refuses when there is one,
and leaves the new one installed.

1. The older release is installed with its own installer. A person starts it, makes
   a server on this PC, and writes a message in it.
2. An installer is built from the "Test copy" programs of this source.
3. That installer is started the way the older Relay starts one it has downloaded,
   and Relay is closed. It stops its own server first. One of its programs stays
   open a little longer, as Windows' inventory service and antivirus programs do.
4. Nobody touches anything: every program is the new one, Relay is open again, the
   server runs, the person is still signed in, and the message is there.
5. The new Relay is closed and opened several times. Each time its server and
   everything around it has to be gone, or the next update would be refused.

Relay 2.1.0 was published with an installer that stopped at step 3.

What it leaves out: finding, downloading and checking the update, because Relay
takes one only from the real, signed feed. The real update after a release shows
that part.

    python3 scripts/test-real-update.py wanted

is for the workflow: does the newest commit touch any of this?
"""
from __future__ import annotations
import argparse
import configparser
import contextlib
import ctypes
import hashlib
import importlib.util
import json
import os
import pathlib
import re
import secrets
import shutil
import subprocess
import sys
import threading
import time
import traceback
import urllib.request

try:
    import winreg
except ImportError:
    winreg = None

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
# Everything between "Restart to update" and the new Relay hosting again.
TOUCHED_BY = (
    'Cargo.toml', 'deploy/windows/', 'launcher/', 'iroh-helper/', 'network-helper/', 'crates/relay-updater/',
    'crates/relay-protocol/src/installation', 'crates/relay-client/src/iroh_route',
    'crates/relay-client/src/local_host', 'crates/relay-client/src/network_local_lifecycle',
    'crates/relay-client/src/network_shutdown', 'crates/relay-client/src/update_ui', 'crates/relay-client/src/main.rs',
    'crates/relay-server/src/iroh_host', 'crates/relay-server/src/main.rs', 'scripts/assemble-windows-payload.py',
    'scripts/build-launcher.ps1', 'scripts/build-windows-installer.py', 'scripts/hosting-paths.ps1',
    'scripts/launch-stack.ps1', 'scripts/shell-runtime.ps1', 'scripts/supervise-stack.ps1',
    'scripts/test-real-update.py', '.github/workflows/test-copy.yml',
)
PROGRAMS = ('relay.exe', 'dist/relay.exe', 'dist/relay-server.exe', 'dist/livekit-server.exe',
            'dist/relay-network.exe', 'dist/relay-iroh.exe')
HOSTING = {'relay.exe', 'relay-server.exe', 'livekit-server.exe', 'relay-iroh.exe'}
NO_WINDOW = 0x08000000
BEFORE, AFTER = 'Written before the update.', 'Written after the update.'


def beside(name):
    spec = importlib.util.spec_from_file_location(name.replace('-', '_'), HERE / f'{name}.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def digest(path):
    with open(path, 'rb') as file:
        return hashlib.file_digest(file, 'sha256').hexdigest()


def within(seconds, test, pause=0.1):
    end = time.monotonic() + seconds
    while True:
        found = test()
        if found or time.monotonic() > end:
            return found
        time.sleep(pause)


# ---- Windows ----

class Windows:
    """The few calls to Windows itself."""

    def __init__(self):
        from ctypes import wintypes
        self.types = wintypes
        self.kernel = ctypes.WinDLL('kernel32', use_last_error=True)
        self.user = ctypes.WinDLL('user32', use_last_error=True)
        handle, number, text, pointer = wintypes.HANDLE, wintypes.DWORD, wintypes.LPCWSTR, ctypes.c_void_p
        for name, result, given in (
            ('CreateEventW', handle, [pointer, wintypes.BOOL, wintypes.BOOL, text]),
            ('CreateFileW', handle, [text, number, number, pointer, number, number, handle]),
            ('CreateFileMappingW', handle, [handle, pointer, number, number, number, text]),
            ('OpenProcess', handle, [number, wintypes.BOOL, number]),
            ('SetEvent', wintypes.BOOL, [handle]),
            ('CloseHandle', wintypes.BOOL, [handle]),
            ('WaitForSingleObject', number, [handle, number]),
            ('GetProcessTimes', wintypes.BOOL, [handle] + [ctypes.POINTER(wintypes.FILETIME)] * 4),
            ('QueryFullProcessImageNameW', wintypes.BOOL, [handle, number, wintypes.LPWSTR, ctypes.POINTER(number)]),
            ('K32EnumProcesses', wintypes.BOOL, [pointer, number, ctypes.POINTER(number)]),
        ):
            call = getattr(self.kernel, name)
            call.restype, call.argtypes = result, given
        self.user.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
        self.visitor = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

    def running(self, folder):
        """pid -> name of every program that runs from this folder."""
        pids, used = (self.types.DWORD * 8192)(), self.types.DWORD()
        self.kernel.K32EnumProcesses(pids, ctypes.sizeof(pids), ctypes.byref(used))
        found, start = {}, str(folder).lower() + '\\'
        for pid in pids[:used.value // 4]:
            process = self.kernel.OpenProcess(0x1000, False, pid)
            if not process:
                continue
            path, size = ctypes.create_unicode_buffer(32768), self.types.DWORD(32768)
            if self.kernel.QueryFullProcessImageNameW(process, 0, path, ctypes.byref(size)):
                if path.value.lower().startswith(start):
                    found[pid] = path.value.rpartition('\\')[2].lower()
            self.kernel.CloseHandle(process)
        return found

    def windows(self, pids):
        """(window, class, title and everything written in it) of the visible windows of these programs."""
        found = []

        def words(window):
            text = ctypes.create_unicode_buffer(1024)
            self.user.GetWindowTextW(self.types.HWND(window), text, 1024)
            return text.value

        def visit(window, _):
            pid, kind = self.types.DWORD(), ctypes.create_unicode_buffer(256)
            self.user.GetWindowThreadProcessId(self.types.HWND(window), ctypes.byref(pid))
            if pid.value in pids and self.user.IsWindowVisible(self.types.HWND(window)):
                self.user.GetClassNameW(self.types.HWND(window), kind, 256)
                inside = []
                self.user.EnumChildWindows(
                    self.types.HWND(window), self.visitor(lambda child, _: inside.append(words(child)) or True), 0)
                found.append((window, kind.value, words(window), ' | '.join(text for text in inside if text)))
            return True

        self.user.EnumWindows(self.visitor(visit), 0)
        return found

    def close_window(self, window):
        self.user.PostMessageW(window, 0x10, 0, 0)

    def process(self, pid):
        """Its handle, and its number with the time it was made, as Relay names itself to the installer."""
        process = self.kernel.OpenProcess(0x101000, False, pid)
        times = [self.types.FILETIME() for _ in range(4)]
        if not process or not self.kernel.GetProcessTimes(process, *map(ctypes.byref, times)):
            raise ctypes.WinError(ctypes.get_last_error())
        return process, f'{pid}-{times[0].dwLowDateTime}-{times[0].dwHighDateTime}'

    def wait(self, handle, seconds):
        return self.kernel.WaitForSingleObject(handle, int(seconds * 1000)) == 0

    def event(self, name):
        event = self.kernel.CreateEventW(None, True, False, name)
        if not event:
            raise ctypes.WinError(ctypes.get_last_error())
        return event

    def look_into(self, path):
        """Opens a program the way Windows' inventory service does: nobody can
        replace it until the returned function is called."""
        file = self.kernel.CreateFileW(str(path), 0x80000000, 7, None, 3, 0, None)
        view = self.kernel.CreateFileMappingW(file, None, 0x1000002, 0, 0, None)
        if not view:
            raise ctypes.WinError(ctypes.get_last_error())
        return lambda: (self.kernel.CloseHandle(view), self.kernel.CloseHandle(file))


# ---- the installers ----

def version_of(tag):
    found = re.fullmatch(r'v(\d+)\.(\d+)\.(\d+)', tag)
    return tuple(map(int, found.groups())) if found else None


def older_release(releases, source, wanted):
    """`wanted` is a tag, or "previous": the newest one below this source's version."""
    usable = {version_of(release['tag_name']): release for release in releases
              if not release['draft'] and not release['prerelease'] and version_of(release['tag_name'])}
    if wanted != 'previous':
        return usable[version_of(wanted)]
    return usable[max(version for version in usable if version < source)]


def source_version():
    return version_of('v' + re.search(r'(?m)^version = "([^"]+)"', (ROOT / 'Cargo.toml').read_text(encoding='utf-8'))[1])


def published(copies, wanted, folder):
    releases = copies.gh(f'repos/{copies.REPOSITORY}/releases?per_page=50')
    release = older_release(releases, source_version(), wanted)
    asset = next(asset for asset in release['assets'] if asset['name'] == 'Relay-Setup.exe')
    path = folder / f'{release["tag_name"]}-Setup.exe'
    copies.take(asset, path)
    if asset['digest'] != 'sha256:' + digest(path):
        sys.exit(f'FAILED: {path.name} did not arrive whole')
    return path


def build_installer(copies, app, compiler, folder):
    """An installer from this source and the programs "Test copy" built of it. What no
    source here makes (the video server) comes from the installed older Relay."""
    stored, programs, helpers = copies.on_shelf(copies.shelf()), folder / 'programs', folder / 'helpers'
    (helpers / 'dist').mkdir(parents=True)
    programs.mkdir()
    for file in copies.BUILT_FROM:
        name = copies.built_name(file)
        if name not in stored:
            sys.exit(f'FAILED: "Test copy" has not built {name}')
        copies.take(stored[name], folder / name)
        target = (helpers / 'dist' if file in ('relay-iroh.exe', 'relay-network.exe') else programs) / file
        if file.endswith('.exe'):
            copies.unpack(folder / name, target)
        else:
            shutil.move(folder / name, target)
    shutil.copy2(app / 'dist/livekit-server.exe', helpers / 'dist')
    shutil.copytree(app / 'licenses', helpers / 'licenses')
    shutil.copyfile(app / 'licenses/LICENSE-libwebrtc.md', helpers / 'LICENSE.md')

    def run(*command):
        done = subprocess.run([str(part) for part in command], cwd=ROOT, capture_output=True, text=True,
                              encoding='utf-8', errors='replace')
        if done.returncode:
            sys.exit(f'FAILED: {pathlib.Path(str(command[1])).name}\n{done.stdout}\n{done.stderr}')
        return done.stdout

    run('powershell', '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', HERE / 'build-launcher.ps1',
        '-OutputPath', folder / 'Relay.exe')
    payload = folder / 'payload'
    run(sys.executable, HERE / 'assemble-windows-payload.py', '--binaries', programs, '--launcher', folder / 'Relay.exe',
        '--helpers', helpers, '--webrtc-sdk', helpers, '--web-ui', programs / 'web.zip', '--output', payload)
    sequence = json.loads((payload / 'build-info.json').read_text(encoding='utf-8'))['client_build']['sequence']
    made = json.loads(run(
        sys.executable, HERE / 'build-windows-installer.py', '--payload', payload, '--manifest', payload / 'manifest.json',
        '--compiler', compiler, '--output', folder / 'installer', '--sequence', sequence, '--require-build-identity'))
    return pathlib.Path(made['installer']), payload


# ---- Relay ----

class Relay:
    """The installed Relay, with a profile of its own, driven like a person would."""

    def __init__(self, windows, ui, person, app, folder, out):
        self.windows, self.ui, self.person, self.app, self.out = windows, ui, person, app, out
        self.data, self.pid, self.steps = folder / 'server-data', None, None
        self.started = None
        # Not one that Windows hands out: asking such a port before Relay listens can
        # be given the same number at this end, and then the question answers itself.
        self.port = 9333
        for part in ('config', 'encryption', 'server-data'):
            (folder / part).mkdir(parents=True)
        (folder / 'config/preferences.json').write_text(json.dumps({
            'username': 'test', 'close_to_tray': False,
            'audio': {'sounds_enabled': False, 'input_device': 'none', 'output_device': 'none'}}))
        self.log = folder / 'logs/relay.log'
        # The installer hands these on to the Relay it opens.
        self.env = {name: value for name, value in os.environ.items() if not name.upper().startswith('RELAY_')} | {
            'RELAY_PROFILE_DIR': str(folder), 'RELAY_CONFIG_DIR': str(folder / 'config'),
            'RELAY_CRYPTO_DIR': str(folder / 'encryption'), 'RELAY_SERVER_DATA_DIR': str(self.data),
            'WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS': self.arguments()}

    def arguments(self):
        return f'--remote-debugging-port={self.port} --lang=en-GB'

    @contextlib.contextmanager
    def reachable_window(self):
        """WebView2 does not listen to the environment of an administrator's program,
        and on GitHub's machine everything is one. It listens to a policy."""
        if not ctypes.windll.shell32.IsUserAnAdmin():
            yield
            return
        where = r'SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments'
        with winreg.CreateKeyEx(winreg.HKEY_LOCAL_MACHINE, where, 0, winreg.KEY_ALL_ACCESS) as key:
            winreg.SetValueEx(key, 'relay.exe', 0, winreg.REG_SZ, self.arguments())
            try:
                yield
            finally:
                winreg.DeleteValue(key, 'relay.exe')

    def start(self):
        self.started = subprocess.Popen(
            [str(self.app / 'dist/relay.exe')], cwd=self.app, env=self.env, creationflags=NO_WINDOW,
            stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.find()

    def find(self, seconds=60):
        """The running app and the page in its window."""
        def window():
            for pid, name in self.windows.running(self.app).items():
                if name == 'relay.exe' and any(title == 'Relay' for _, _, title, _ in self.windows.windows({pid})):
                    return pid
        self.pid = within(seconds, window)
        if not self.pid:
            sys.exit(f'FAILED: Relay did not open a window within {seconds} seconds\n{self.state()}')

        listed = 'nobody listens'

        def page():
            nonlocal listed
            try:
                with urllib.request.urlopen(f'http://127.0.0.1:{self.port}/json', timeout=2) as answer:
                    listed = json.load(answer)
            except OSError:
                return None
            return next((page for page in listed if page['type'] == 'page' and 'relay' in page['url']), None)
        found = within(seconds, page, 0.3)
        if not found:
            sys.exit(f'FAILED: the page in Relay\'s window does not answer: {listed}\n{self.state()}')
        count = self.steps.count if self.steps else 0
        self.person.steps = self.steps = self.ui.Walk(
            self.ui.proof.Page(found['webSocketDebuggerUrl']), str(self.out), count)

    def state(self):
        running, code = self.windows.running(self.app), self.started.poll()
        return (f'the app last started here: {"runs" if code is None else f"ended with {code:#x}"}\n'
                f'programs: {running}\nwindows: {self.windows.windows(set(running))}')

    def hosts(self, seconds=90):
        if not within(seconds, lambda: HOSTING <= set(self.windows.running(self.app).values()), 0.3):
            self.steps.stop(f'the server does not run; running: {sorted(self.windows.running(self.app).values())}')

    def leave(self):
        """Closes the window as a person does. Returns the seconds until Relay had ended."""
        process, _ = self.windows.process(self.pid)
        began = time.monotonic()
        for window, _, title, _ in self.windows.windows({self.pid}):
            if title == 'Relay':
                self.windows.close_window(window)
        if not self.windows.wait(process, 60):
            sys.exit('FAILED: Relay was still running 60 seconds after its window was closed')
        self.windows.kernel.CloseHandle(process)
        return time.monotonic() - began

    def left_behind(self):
        """What of its server is still there. Relay refuses to update or host again while there is any."""
        records = [name for name in ('server-runtime.json', 'stack-instance.json') if (self.data / name).exists()]
        return records + sorted(self.windows.running(self.app).values())


def update(windows, relay, installer, out):
    """What Relay does with an installer it has downloaded: see relay-updater/src/handoff.rs."""
    record = configparser.ConfigParser()
    record.read(relay.app / 'relay-installation.ini')
    process, identity = windows.process(relay.pid)
    name = 'Local\\RelayUpdate-' + secrets.token_hex(32)
    ready, commit, _cancel = [windows.event(f'{name}-{kind}') for kind in ('ready', 'commit', 'cancel')]
    setup = subprocess.Popen([
        str(installer), '/LANG=english', f'/RELAYPARENT={identity}', f'/RELAYHANDOFF={name}', '/RELAYRESTART=1',
        '/VERYSILENT', '/SP-', '/NORESTART', '/RELAYAUTOMATIC=in-place-v2', f'/DIR={relay.app}',
        f'/RELAYBASEVERSION={record["Relay"]["Version"]}', f'/RELAYBASESEQUENCE={record["Relay"]["Sequence"]}',
        f'/RELAYBASEHASH={record["Relay"]["PayloadSHA256"]}', f'/LOG={out / "update.log"}',
    ], env=relay.env, cwd=relay.app.parent, creationflags=NO_WINDOW)
    if not windows.wait(ready, 60):
        sys.exit(f'FAILED: the installer did not get ready (ended with {setup.poll()})')

    let_go = windows.look_into(relay.app / 'dist/livekit-server.exe')

    def inventory():
        windows.wait(process, 90)
        time.sleep(2)
        let_go()
    threading.Thread(target=inventory).start()

    windows.kernel.SetEvent(commit)
    seconds = relay.leave()
    left = relay.left_behind()
    print(f'the older Relay closed in {seconds:.1f} s; left behind: {left or "nothing"}', flush=True)

    began, messages = time.monotonic(), []
    while setup.poll() is None and time.monotonic() - began < 240:
        for window, kind, title, text in windows.windows(family(setup.pid)):
            if kind in ('#32770', 'TMsgForm', 'TTaskDialogForm'):
                messages.append(f'{title}: {text}')
                windows.close_window(window)
        time.sleep(0.3)
    if messages:
        sys.exit('FAILED: the installer showed a message: ' + ' // '.join(messages))
    if setup.poll() != 0:
        sys.exit(f'FAILED: the installer ended with {setup.poll()}')
    print(f'ok installed {time.monotonic() - began:.0f} s after the older Relay had ended', flush=True)


def picture(path):
    """The whole screen, for what is not in Relay's page."""
    subprocess.run(['powershell', '-NoProfile', '-Command', f'''
        Add-Type -AssemblyName System.Windows.Forms, System.Drawing
        $size = [Windows.Forms.Screen]::PrimaryScreen.Bounds.Size
        $picture = New-Object Drawing.Bitmap $size.Width, $size.Height
        [Drawing.Graphics]::FromImage($picture).CopyFromScreen(0, 0, 0, 0, $size)
        $picture.Save('{path}', [Drawing.Imaging.ImageFormat]::Jpeg)'''], creationflags=NO_WINDOW)


def crashes():
    """What Windows wrote down about programs that crashed."""
    return subprocess.run(['powershell', '-NoProfile', '-Command', '''
        Get-WinEvent -FilterHashtable @{LogName='Application'; ProviderName='Application Error', 'Application Hang'} -MaxEvents 5 `
          -ErrorAction SilentlyContinue | ForEach-Object Message'''],
        capture_output=True, text=True, creationflags=NO_WINDOW).stdout


def family(pid):
    """An installer runs as a second program that the first one starts."""
    listed = subprocess.run(
        ['powershell', '-NoProfile', '-Command',
         f'Get-CimInstance Win32_Process -Filter "ParentProcessId={pid}" | ForEach-Object ProcessId'],
        capture_output=True, text=True).stdout.split()
    return {pid, *map(int, listed)}


def installed_folder():
    return pathlib.Path(os.environ['LOCALAPPDATA']) / 'Programs/Relay'


def run(options):
    if os.name != 'nt':
        sys.exit('This needs Windows.')
    app = installed_folder()
    if app.exists():
        sys.exit(f'Relay is installed in {app}. This test would replace it; use a PC without Relay.')
    copies, accounts = beside('test-copy'), beside('test-accounts-and-servers')
    ui, windows, out = accounts.ui, Windows(), pathlib.Path(options.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    work = pathlib.Path(options.work or out / 'work').resolve()
    work.mkdir(parents=True)

    def setup(program, name):
        code = subprocess.run([str(program), '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', f'/LOG={out / name}'],
                              creationflags=NO_WINDOW, timeout=600).returncode
        if code:
            sys.exit(f'FAILED: {program.name} ended with {code}')

    old = published(copies, options.old, work)
    setup(old, 'install-older.log')
    print(f'ok installed {old.name}', flush=True)
    began = time.monotonic()
    new, payload = build_installer(copies, app, options.compiler, work)
    print(f'ok built {new.name} in {time.monotonic() - began:.0f} s', flush=True)

    person = object.__new__(accounts.Pc)  # Only its steps inside the window.
    relay = Relay(windows, ui, person, app, work / 'profile', out)
    try:
        with relay.reachable_window():
            follow(relay, person, accounts, new, payload, options.closes)
        print('ok everything', flush=True)
    except SystemExit:
        raise
    except Exception:
        traceback.print_exc()
        sys.exit('FAILED')
    finally:
        picture(out / 'the-screen-at-the-end.jpg')
        print(crashes(), flush=True)
        for source in (relay.log, *relay.data.glob('logs/*.log')):
            with contextlib.suppress(OSError):
                shutil.copy2(source, out)
                last = source.read_text(encoding='utf-8', errors='replace').splitlines()[-40:]
                print(f'---- the end of {source.name}', *last, sep='\n', flush=True)


def follow(relay, person, accounts, new, payload, closes):
    relay.start()
    steps = relay.steps
    # Up to 2.1.5, hosting was behind "Continue as guest".
    hosting = 'Host a server on this PC'
    steps.until('the start screen', lambda: steps.has(hosting) or steps.try_click('Continue as guest'), 90)
    steps.click(hosting)
    steps.click('Create server')
    steps.see('Create the first account', 90)
    person.account('Olga', accounts.ui.PASSWORD, 'Create the first account')
    steps.see('Your server is ready', 90)
    steps.click('Later')
    person.inside()
    person.enter(accounts.OWN_SERVER)
    person.say(BEFORE)
    steps.see(BEFORE)
    relay.hosts()
    steps.done('older-relay-hosts')

    update(relay.windows, relay, new, relay.out)
    wrong = [name for name in (*PROGRAMS, 'dist/web.zip', 'scripts/supervise-stack.ps1')
             if digest(relay.app / name) != digest(payload / name)]
    if wrong:
        sys.exit(f'FAILED: these are not the new ones: {wrong}')
    relay.find()
    person.inside()
    relay.hosts()
    person.enter(accounts.OWN_SERVER)
    relay.steps.see(BEFORE)
    person.say(AFTER)
    relay.steps.see(AFTER)
    relay.steps.done('new-relay-hosts-again')

    for number in range(1, closes + 1):
        seconds = relay.leave()
        # The Relay that closes has already waited for its server.
        left = relay.left_behind()
        print(f'close {number}: {seconds:.1f} s; left behind: {left or "nothing"}', flush=True)
        if left:
            sys.exit('FAILED: the server had not stopped when Relay was gone; an update would be refused')
        relay.start()
        person.inside()
        relay.hosts()
    relay.steps.done('hosts-after-every-start')
    relay.leave()


def wanted(_options):
    parts = beside('changed-parts')
    paths = parts.changed('HEAD^1', with_local=False)
    hit = [path for path in paths if path.startswith(TOUCHED_BY)]
    print('a real update is tried:', ', '.join(hit[:5]) if hit else 'no, nothing of it has changed')
    with open(os.environ['GITHUB_OUTPUT'], 'a', encoding='utf-8') as output:
        output.write(f'update={"true" if hit else "false"}\n')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(required=True)
    command = commands.add_parser('run')
    command.add_argument('--old', default='previous', help='a tag such as v2.0.12, or "previous"')
    command.add_argument('--compiler', required=True, help='ISCC.exe of Inno Setup 7')
    command.add_argument('--out', required=True, help='folder for pictures and logs')
    command.add_argument('--work', help='folder for the programs; needs 2 GB')
    command.add_argument('--closes', type=int, default=5)
    command.set_defaults(do=run)
    commands.add_parser('wanted').set_defaults(do=wanted)
    options = parser.parse_args()
    options.do(options)


if __name__ == '__main__':
    main()
