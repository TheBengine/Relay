#!/usr/bin/env python3
"""Makes the folder that relay-web serves, around the wasm of a crate.

    python3 scripts/page.py <built present window> <folder of wasm-bindgen's files> <out> [<crate>]

Styles, fonts, pictures and sounds are the present window's own files. Its
style files are joined in the order in which it loads them (STYLES), so that
rules of equal weight win or lose as they do there.
"""
import os, re, shutil, sys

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

page = open(os.path.join(built, 'index.html')).read()
head = re.sub(r'<script\b.*?</script>|<link (?:crossorigin )?data-fluxer-entry[^>]*>|<link rel="expect"[^>]*>', '', page[:page.index('</head>')], flags=re.S)
theme = '''<script nonce="{{CSP_NONCE_PLACEHOLDER}}">(()=>{const d=document.documentElement;document.hasFocus()&&d.classList.add("window-focused");try{const t=localStorage.getItem("theme");t&&d.classList.add("theme-"+t);const z=parseInt(localStorage.getItem("fluxer:accessibility:zoom-preboot"),10);z>=50&&z<=200&&d.style.setProperty("--custom-zoom",String(z))}catch{}location.pathname==="/"&&!/^#(?:.*&)?handoff=/.test(location.hash)&&history.replaceState(null,"","/channels/@me"+location.search+location.hash)})()</script>'''
with open(os.path.join(out, 'index.html'), 'w') as f:
    f.write(head + theme + f'<link rel="stylesheet" href="/assets/window.css"><link rel="modulepreload" href="/assets/{crate}.js"><link rel="preload" as="fetch" type="application/wasm" crossorigin href="/assets/{crate}_bg.wasm"></head><body><div id="root"></div><script type="module" nonce="{{{{CSP_NONCE_PLACEHOLDER}}}}">import start from "/assets/{crate}.js";start({{module_or_path:"/assets/{crate}_bg.wasm"}})</script></body></html>\n')
for name in os.listdir(made):
    if name.startswith(crate) or name == 'snippets':
        source, target = os.path.join(made, name), os.path.join(out, 'assets', name)
        shutil.copytree(source, target, dirs_exist_ok=True) if os.path.isdir(source) else shutil.copy(source, target)
print(out, 'with', len(STYLES), 'style files joined')
