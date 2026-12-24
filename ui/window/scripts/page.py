#!/usr/bin/env python3
"""Makes the folder that relay-web serves, around the wasm of a crate.

    python3 scripts/page.py <built present window> <folder of wasm-bindgen's files> <out> [<crate>]

When <out> is the present window's own folder, ours is put beside it: the page
index-rust.html and one folder in assets/. That is how Relay ships both.

Styles, fonts, pictures and sounds are the present window's own files. Its
style files are joined in the order in which it loads them, so that rules of
equal weight win or lose as they do there. styles.txt names each file by a
piece of text that stands in no other one, since their own names change with
what is in them. When one is not found, the present window changed how it
splits its styles, and styles.txt has to follow.

Relay's window keeps what lies in assets/ for good, by its name. So everything
of ours goes into assets/<what is in it>/: after an update no old file is used.
The page says which folder in `relay-own-files` (`view::dom::own_file`).
Without a crate (`none`, for the gallery) it all lies in assets/ itself.
"""
import hashlib, json, os, re, shutil, sys

built, made, out = sys.argv[1:4]
crate = (sys.argv[4] if len(sys.argv) > 4 else 'app').replace('-', '_')
beside = os.path.realpath(built) == os.path.realpath(out)
SKIP = ('.js', '.mjs', '.css', '.wasm', '.gz', '.map', '.onnx')

css = {name: open(os.path.join(built, 'assets', name)).read() for name in os.listdir(os.path.join(built, 'assets')) if name.endswith('.css')}
def style(mark):
    found = [name for name, text in css.items() if mark in text]
    assert len(found) == 1, f'{mark!r} of styles.txt stands in {len(found)} style files of the present window'
    return found[0]
STYLES = [style(mark) for mark in open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'styles.txt')).read().splitlines()]
assert len(set(STYLES)) == len(STYLES), 'two lines of styles.txt mean the same file'
unknown = [name for name, text in css.items() if name not in STYLES and 'module__' in text and not text.startswith('@font-face')]
assert not unknown, f'the present window has style files that styles.txt does not know: {unknown}'

os.makedirs(os.path.join(out, 'assets'), exist_ok=True)
for name in [] if beside else os.listdir(os.path.join(built, 'assets')):
    target = os.path.join(out, 'assets', name)
    if not name.endswith(SKIP) and not os.path.exists(target):
        os.link(os.path.join(built, 'assets', name), target) if os.stat(built).st_dev == os.stat(out).st_dev else shutil.copy(os.path.join(built, 'assets', name), target)
for name in ('static',):
    if not os.path.exists(os.path.join(out, name)):
        shutil.copytree(os.path.join(built, name), os.path.join(out, name), copy_function=os.link if os.stat(built).st_dev == os.stat(out).st_dev else shutil.copy2)
for name in () if beside else ('manifest.json', 'robots.txt', 'version.json', 'LICENSE', 'NOTICE.md'):
    shutil.copy(os.path.join(built, name), out)

fonts = [n for n in css if n not in STYLES]
with open(os.path.join(out, 'assets/window.css'), 'w') as joined:
    for name in STYLES:
        joined.write(css[name] + '\n')
for name in [] if beside else fonts:  # Chinese, Japanese and Korean, asked for when needed; formulas
    shutil.copy(os.path.join(built, 'assets', name), os.path.join(out, 'assets', name))

# What a message can ask for later: colours in code, formulas (libraries/README.md).
libraries = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'libraries')
def put(source, *target):
    target = os.path.join(out, 'assets', *target)
    os.makedirs(os.path.dirname(target), exist_ok=True)
    if os.path.exists(target):
        os.remove(target)
    os.link(source, target) if os.stat(source).st_dev == os.stat(out).st_dev else shutil.copy(source, target)
grammars = dict(line.split() for line in open(os.path.join(libraries, 'highlight/grammars.txt')))
grammars['host'] = '348c324571ccf375.wasm'
for file in grammars.values():  # 190 MB: both windows use the same files.
    if beside:
        assert os.path.exists(os.path.join(built, 'assets', file)), f'{file} of grammars.txt is not in the present window'
    else:
        put(os.path.join(built, 'assets', file), file)
os.makedirs(os.path.join(out, 'assets/highlight'), exist_ok=True)
with open(os.path.join(out, 'assets/highlight/grammars.json'), 'w') as f:
    json.dump(grammars, f)
for name in ('worker.js', 'arborium.js', 'arborium_host.js', 'grammar.js'):
    shutil.copy(os.path.join(libraries, 'highlight', name), os.path.join(out, 'assets/highlight', name))
os.makedirs(os.path.join(out, 'assets/katex'), exist_ok=True)
shutil.copy(os.path.join(libraries, 'katex/katex.min.js'), os.path.join(out, 'assets/katex'))
shutil.copy(os.path.join(built, 'assets', style('KaTeX_AMS')), os.path.join(out, 'assets/katex/katex.css'))

for name in os.listdir(made):
    if name.startswith(crate) or name == 'snippets':
        source, target = os.path.join(made, name), os.path.join(out, 'assets', name)
        shutil.copytree(source, target, dirs_exist_ok=True) if os.path.isdir(source) else shutil.copy(source, target)

assets, own = os.path.join(out, 'assets'), '/assets/'
if crate != 'none':
    ours = [name for name in ('window.css', 'highlight', 'katex', 'snippets', crate + '.js', crate + '_bg.wasm') if os.path.exists(os.path.join(assets, name))]
    files = sorted(os.path.join(folder, file) for name in ours for folder, _, found in os.walk(os.path.join(assets, name)) for file in found)
    files += [os.path.join(assets, name) for name in ours if os.path.isfile(os.path.join(assets, name))]
    seen = hashlib.sha256()
    for file in files:
        seen.update(os.path.relpath(file, assets).encode() + b'\0' + hashlib.sha256(open(file, 'rb').read()).digest())
    folder = 'own-' + seen.hexdigest()[:16]
    for name in os.listdir(assets):
        if name.startswith('own-'):
            shutil.rmtree(os.path.join(assets, name))
    os.makedirs(os.path.join(assets, folder))
    for name in ours:
        os.rename(os.path.join(assets, name), os.path.join(assets, folder, name))
    own = f'/assets/{folder}/'

if crate != 'none':
    # Pictures and sounds that the program asks for by the present window's names.
    program = open(os.path.join(out + own, crate + '_bg.wasm'), 'rb').read()
    gone = sorted({name.decode() for name in re.findall(rb'[0-9a-f]{16}\.(?:avif|webp|png|svg|jpg|gif|mp3|ogg|woff2|css|wasm)', program) if not os.path.exists(os.path.join(out, 'assets', name.decode()))})
    assert not gone, f'the program names files that the present window no longer has: {gone}'

page = open(os.path.join(built, 'index.html')).read()
# Two scripts of the present window's page stay as they are: the picture of the last screen and the grey window that
# show before anything is loaded. Their pages are small and must not wait for the wasm. What is kept for them has a
# format and a build of its own here (area-frame/src/boot_state/store.js reads them from the page).
FORMAT = 'R1'
scripts = re.findall(r'<script data-cfasync="false" nonce=[^>]*>(.*?)</script>', page, flags=re.S)
def kept_script(mark, changes):
    script, = (text for text in scripts if mark in text)
    for old, new in changes:
        assert script.count(old) == 1, f'{old} stands {script.count(old)} times in the script with {mark}'
        script = script.replace(old, new)
    return '<script nonce="{{CSP_NONCE_PLACEHOLDER}}">' + script + '</script>'
build = own.strip('/').split('-')[-1] if crate != 'none' else 'none'
version, = {found for text in scripts if 'fluxer:boot:frame-shown' in text for found in re.findall(r'\bM="([^"]*)"', text)}  # Of the present window.
last_screen = kept_script('fluxer:boot:frame-shown', [('F="7.4"', f'F="{FORMAT}"'), (f'M="{version}"', f'M="{build}"')])
# `__FLUXER_BOOT_SHELL__()`: the same grey window, drawn by the live one while it connects.
grey_window = kept_script('const mr=()=>', [
    ('const mr=()=>{try{', 'const mr=ask=>{try{'),
    ('if(ne==null&&Ae==null)return;', 'if(ask)return ne!=null?Br(ne):"";if(ne==null&&Ae==null)return;'),
    ('if(document.documentElement.getAttribute("data-boot-state")!=="expected"){mr();return}',
     'window.__FLUXER_BOOT_SHELL__=()=>mr(1)||"";if(document.documentElement.getAttribute("data-boot-state")!=="expected"){mr();return}'),
])
head = re.sub(r'<script\b.*?</script\b[^>]*>|<link (?:crossorigin )?data-fluxer-entry[^>]*>|<link rel="expect"[^>]*>', '', page[:page.index('</head>')], flags=re.S | re.I)
theme = '''<script nonce="{{CSP_NONCE_PLACEHOLDER}}">(()=>{const d=document.documentElement;document.hasFocus()&&d.classList.add("window-focused");try{const t=localStorage.getItem("theme");t&&d.classList.add("theme-"+t);const z=parseInt(localStorage.getItem("fluxer:accessibility:zoom-preboot"),10);z>=50&&z<=200&&d.style.setProperty("--custom-zoom",String(z))}catch{}location.pathname==="/"&&!/^#(?:.*&)?handoff=/.test(location.hash)&&history.replaceState(null,"","/channels/@me"+location.search+location.hash)})()</script>'''
crash = open(os.path.join(os.path.dirname(libraries), 'crates/app/src/crash.js')).read()
crash = f'<script nonce="{{{{CSP_NONCE_PLACEHOLDER}}}}">{crash}</script>'
# The first lines of the page start reading and compiling the program and ask for its small files, which else wait for
# app.js to name them. The program starts after the last screen shows, or it would hold that up. The styles are only
# asked for here: a script waits for a style sheet that stands before it.
small = sorted(own + os.path.relpath(file, os.path.join(assets, os.path.basename(own.strip('/')))).replace(os.sep, '/')
               for folder, _, found in os.walk(os.path.join(out + own, 'snippets')) for file in (os.path.join(folder, n) for n in found) if file.endswith('.js'))
first = f'''<script nonce="{{{{CSP_NONCE_PLACEHOLDER}}}}">(window.__relayProgram=WebAssembly.compileStreaming(fetch("{own}{crate}_bg.wasm"))).catch(()=>{{}})</script><link rel="preload" as="style" href="{own}window.css">''' + ''.join(f'<link rel="modulepreload" href="{name}">' for name in [f'{own}{crate}.js', *small])
head = head.replace('<meta charset="utf-8">', '<meta charset="utf-8">' + first, 1)
assert first in head
start = f'''Promise.all([import("{own}{crate}.js"),window.__relayProgram,window.__FLUXER_BOOT_FRAME__?.settled]).then(([made,program])=>made.default({{module_or_path:program}})).catch((error)=>window.__relayCrash(error,false))'''
with open(os.path.join(out, 'index-rust.html' if beside else 'index.html'), 'w') as f:
    f.write(head + f'<meta name="relay-boot-state" content="{build}" data-format="{FORMAT}">' + theme + last_screen + crash + f'<meta name="relay-own-files" content="{own}"><link rel="stylesheet" href="{own}window.css"></head><body><div id="root"></div>' + grey_window + f'<script type="module" nonce="{{{{CSP_NONCE_PLACEHOLDER}}}}">{start}</script></body></html>\n')
print(out, 'with', len(STYLES), 'style files joined')
