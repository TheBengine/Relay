import importlib.util, os, pathlib, subprocess, sys, time, urllib.request
spec = importlib.util.spec_from_file_location('u', pathlib.Path(__file__).with_name('test-real-update.py'))
u = importlib.util.module_from_spec(spec); spec.loader.exec_module(u)
copies, accounts, w = u.beside('test-copy'), u.beside('test-accounts-and-servers'), u.Windows()
work = pathlib.Path(sys.argv[2]); work.mkdir(parents=True)
old = u.published(copies, sys.argv[1], work)
subprocess.run([str(old), '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'], check=True)
app = u.installed_folder()
for name, extra in {'plain': {}, 'llvmpipe': {'GALLIUM_DRIVER': 'llvmpipe'}, 'softpipe': {'GALLIUM_DRIVER': 'softpipe'},
                    'llvmpipe-noproof': {'GALLIUM_DRIVER': 'llvmpipe', 'NOPORT': '1'}}.items():
    r = u.Relay(w, accounts.ui, None, app, work / name, work)
    env = r.env | extra | {'LIBGL_DEBUG': 'verbose', 'MESA_DEBUG': '1', 'RUST_BACKTRACE': '1', 'EGL_LOG_LEVEL': 'debug', 'MESA_LOG': 'stderr'}
    if 'NOPORT' in extra: del env['WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS']
    err = open(work / f'{name}.txt', 'wb')
    p = subprocess.Popen([str(app / 'dist/relay.exe')], cwd=app, env=env, stdin=subprocess.DEVNULL, stdout=err, stderr=err)
    began, seen = time.time(), []
    while time.time() - began < 25 and p.poll() is None:
        now = [(k, t) for _, k, t, _ in w.windows({p.pid})]
        if not seen or seen[-1][1] != now: seen.append((round(time.time() - began, 1), now))
        time.sleep(.1)
    print('==', name, p.poll() if p.poll() is None else hex(p.poll()), round(time.time() - began, 1), seen)
    try: print(urllib.request.urlopen('http://127.0.0.1:9333/json', timeout=3).read()[:300])
    except Exception as e: print(repr(e))
    err.close(); print((work / f'{name}.txt').read_text(errors='replace')[-2500:])
    print(subprocess.run(['powershell', '-NoProfile', '-Command', "Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | ForEach-Object CommandLine | Select -First 1"], capture_output=True, text=True).stdout[:800])
    for log in (work / name).rglob('*.log'):
        if 'logs' in log.parts: print('--', log.name, log.read_text(errors='replace')[-1500:])
    p.kill(); time.sleep(3)
print(subprocess.run(['powershell', '-NoProfile', '-Command', "Get-WinEvent -LogName Application -MaxEvents 15 | Format-List ProviderName, Message"], capture_output=True, text=True).stdout[:6000])
subprocess.run(['reg', 'query', r'HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'])
