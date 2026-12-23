#!/usr/bin/env python3
"""Makes the folder that relay-web serves, around the wasm of a crate.

    python3 scripts/page.py <built present window> <folder of wasm-bindgen's files> <out> [<crate>]

Styles, fonts, pictures and sounds are the present window's own files. Its
style files are joined in the order in which it loads them (STYLES), so that
rules of equal weight win or lose as they do there.
"""
import hashlib, json, os, re, shutil, sys

built, made, out = sys.argv[1:4]
crate = (sys.argv[4] if len(sys.argv) > 4 else 'app').replace('-', '_')
STYLES = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'styles.txt')).read().split()
SKIP = ('.js', '.mjs', '.css', '.wasm', '.gz', '.map', '.onnx')

os.makedirs(os.path.join(out, 'assets'), exist_ok=True)
for name in os.listdir(os.path.join(built, 'assets')):
    target = os.path.join(out, 'assets', name)
    if not name.endswith(SKIP) and not os.path.exists(target):
        os.link(os.path.join(built, 'assets', name), target) if os.stat(built).st_dev == os.stat(out).st_dev else shutil.copy(os.path.join(built, 'assets', name), target)
for name in ('static',):
    if not os.path.exists(os.path.join(out, name)):
        shutil.copytree(os.path.join(built, name), os.path.join(out, name), copy_function=os.link if os.stat(built).st_dev == os.stat(out).st_dev else shutil.copy2)
for name in ('manifest.json', 'robots.txt', 'version.json', 'LICENSE', 'NOTICE.md'):
    shutil.copy(os.path.join(built, name), out)

css = os.listdir(os.path.join(built, 'assets'))
fonts = [n for n in css if n.endswith('.css') and n not in STYLES]
with open(os.path.join(out, 'assets/window.css'), 'w') as joined:
    for name in STYLES:
        joined.write(open(os.path.join(built, 'assets', name)).read() + '\n')
for name in fonts:  # Chinese, Japanese and Korean, asked for when needed; formulas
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
for name, file in {'host': '348c324571ccf375.wasm', **grammars}.items():
    put(os.path.join(built, 'assets', file), 'highlight', name + '.wasm')
with open(os.path.join(out, 'assets/highlight/grammars.json'), 'w') as f:
    json.dump(list(grammars), f)
for name in ('worker.js', 'arborium.js', 'arborium_host.js', 'grammar.js'):
    shutil.copy(os.path.join(libraries, 'highlight', name), os.path.join(out, 'assets/highlight', name))
os.makedirs(os.path.join(out, 'assets/katex'), exist_ok=True)
shutil.copy(os.path.join(libraries, 'katex/katex.min.js'), os.path.join(out, 'assets/katex'))
shutil.copy(os.path.join(built, 'assets/1fa49d450022b9d8.css'), os.path.join(out, 'assets/katex/katex.css'))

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
# relay-web lets the browser keep /assets/ for a year, so what a build changes stands in a folder named after its content.
assets = os.path.join(out, 'assets')
files = [os.path.join(folder, name) for folder, _, names in os.walk(made) for name in names
         if os.path.relpath(os.path.join(folder, name), made).startswith((crate, 'snippets'))]
build = hashlib.sha256()
for path in [os.path.join(assets, 'window.css'), *sorted(files)]:
    build.update(open(path, 'rb').read())
build = build.hexdigest()[:16]
here = '/assets'
if files:  # the gallery makes a page without a program
    here = '/assets/window-' + build
    for name in os.listdir(assets):
        if name.startswith('window-') and os.path.isdir(os.path.join(assets, name)):
            shutil.rmtree(os.path.join(assets, name))
    os.makedirs(out + here)
    os.replace(os.path.join(assets, 'window.css'), out + here + '/window.css')
    for path in files:
        target = os.path.join(out + here, os.path.relpath(path, made))
        os.makedirs(os.path.dirname(target), exist_ok=True)
        shutil.copy(path, target)
last_screen = kept_script('fluxer:boot:frame-shown', [('F="7.4"', f'F="{FORMAT}"'), ('M="2.1.0"', f'M="{build}"')])
# `__FLUXER_BOOT_SHELL__()`: the same grey window, drawn by the live one while it connects.
grey_window = kept_script('const mr=()=>', [
    ('const mr=()=>{try{', 'const mr=ask=>{try{'),
    ('if(ne==null&&Ae==null)return;', 'if(ask)return ne!=null?Br(ne):"";if(ne==null&&Ae==null)return;'),
    ('if(document.documentElement.getAttribute("data-boot-state")!=="expected"){mr();return}',
     'window.__FLUXER_BOOT_SHELL__=()=>mr(1)||"";if(document.documentElement.getAttribute("data-boot-state")!=="expected"){mr();return}'),
])
head = re.sub(r'<script\b.*?</script>|<link (?:crossorigin )?data-fluxer-entry[^>]*>|<link rel="expect"[^>]*>', '', page[:page.index('</head>')], flags=re.S)
theme = '''<script nonce="{{CSP_NONCE_PLACEHOLDER}}">(()=>{const d=document.documentElement;document.hasFocus()&&d.classList.add("window-focused");try{const t=localStorage.getItem("theme");t&&d.classList.add("theme-"+t);const z=parseInt(localStorage.getItem("fluxer:accessibility:zoom-preboot"),10);z>=50&&z<=200&&d.style.setProperty("--custom-zoom",String(z))}catch{}location.pathname==="/"&&!/^#(?:.*&)?handoff=/.test(location.hash)&&history.replaceState(null,"","/channels/@me"+location.search+location.hash)})()</script>'''
# The program is read and compiled at once, but starts after the last screen shows, or it would hold that up.
start = f'''import start from "{here}/{crate}.js";const program=WebAssembly.compileStreaming(fetch("{here}/{crate}_bg.wasm"));await window.__FLUXER_BOOT_FRAME__?.settled;start({{module_or_path:await program}})'''
with open(os.path.join(out, 'index.html'), 'w') as f:
    f.write(head + f'<meta name="relay-boot-state" content="{build}" data-format="{FORMAT}">' + theme + last_screen + f'<link rel="stylesheet" href="{here}/window.css"><link rel="modulepreload" href="{here}/{crate}.js"><link rel="preload" as="fetch" type="application/wasm" crossorigin href="{here}/{crate}_bg.wasm"></head><body><div id="root"></div>' + grey_window + f'<script type="module" nonce="{{{{CSP_NONCE_PLACEHOLDER}}}}">{start}</script></body></html>\n')
print(out, 'with', len(STYLES), 'style files joined')
