// What every run/<area>.mjs uses. The page has the Rust module as `t`, the
// npm packages of $RW_HOME/libs to compare with (`await import('@floating-ui/dom')`),
// and the present window's files under /web/.
import fs from 'node:fs'; import http from 'node:http'; import path from 'node:path'; import {createRequire} from 'node:module'; import {execFileSync} from 'node:child_process';
const {chromium} = createRequire(process.env.NODE_PATH ? process.env.NODE_PATH + '/' : import.meta.url)('playwright');
const [dir, only] = [path.resolve(process.env.PAGE), process.env.ONLY], home = process.env.RW_HOME ?? '/tmp/rw/kit';
const types = {js: 'text/javascript', mjs: 'text/javascript', wasm: 'application/wasm', html: 'text/html', css: 'text/css', svg: 'image/svg+xml', woff2: 'font/woff2'};
const libs = {'@floating-ui/core': 'dist/floating-ui.core.mjs', '@floating-ui/dom': 'dist/floating-ui.dom.mjs', '@floating-ui/utils': 'dist/floating-ui.utils.mjs', '@floating-ui/utils/dom': 'dist/floating-ui.utils.dom.mjs',
	animejs: 'dist/modules/index.js', 'motion-dom': 'dist/es/index.mjs', 'motion-utils': 'dist/es/index.mjs', '@tanstack/virtual-core': 'dist/esm/index.js'};
const imports = Object.fromEntries(Object.entries(libs).map(([name, file]) => [name, '/libs/' + (name.endsWith('/dom') && name.includes('utils') ? '@floating-ui/utils' : name) + '/' + file]));
const html = `<!doctype html><html><head><meta charset="utf-8"><script>window.process = {env: {NODE_ENV: 'production'}}</script><script type="importmap">${JSON.stringify({imports})}</script></head><body><main></main></body></html>`;
const server = http.createServer((q, r) => {
	const url = decodeURIComponent(q.url.split('?')[0]); if (url === '/') { r.setHeader('content-type', 'text/html'); return r.end(html); }
	const file = url.startsWith('/oracle/') ? path.join('target', url) : url.startsWith('/libs/') ? path.join(home, url) : url.startsWith('/web/') ? path.join(home, url) : path.join(dir, url);
	r.setHeader('content-type', types[file.split('.').pop()] ?? 'text/plain'); fs.createReadStream(file).on('error', () => r.writeHead(404).end()).pipe(r); }).listen(0);
await new Promise(r => server.on('listening', r));
const browser = await chromium.launch(); export const page = await browser.newPage({viewport: {width: 1000, height: 700}}); const errors = [];
page.on('pageerror', e => errors.push(e.stack)); page.on('console', m => m.type() === 'error' && errors.push(m.text()));
/** A new page, as if the program was started again. */
export const open = async () => { await page.goto(`http://127.0.0.1:${server.address().port}/`); await page.evaluate(async () => { const m = await import('/ui_base_tests.js'); await m.default(); window.t = m; }); };
await open(); let failed = 0;
/** Shows the page called `name` and runs `f`; without a page of that name give `{page: false}`. */
export const test = async (name, f, {page: shown = name} = {}) => { if (only && !name.startsWith(only)) return; errors.length = 0; const start = Date.now();
	try { if (shown) await page.evaluate(n => { t.take_log(); t.show(n, document.querySelector('main')); }, shown); await f(page); if (errors.length) throw Error(errors.join('\n')); console.log(`ok   ${name}  ${Date.now() - start} ms`); }
	catch (e) { failed++; console.log(`FAIL ${name}\n     ${String(e.message ?? e).slice(0, 1500)}\n${errors.join('\n').slice(0, 2500)}`); await open(); return; }
	await page.evaluate(() => t.clear()).catch(open); };
export const is = (a, b, what = '') => { const [x, y] = [a, b].map(v => JSON.stringify(v)); if (x !== y) throw Error(`${what}\n     got  ${x}\n     want ${y}`); };
export const near = (a, b, by = 0.01, what = '') => { if (!(Math.abs(a - b) <= by)) throw Error(`${what}: got ${a}, want ${b} within ${by}`); };
export const log = () => page.evaluate(() => t.take_log());
/** Builds oracle/<area>.tsx (the present window's own components) and loads it as `o`: `o.show(name, main)`, `o.clear()`, `o.take_log()`; `{load: false}` only builds it. */
const built = new Set();
export const oracle = async (area, {load = true} = {}) => { if (!built.has(area)) { built.add(area); execFileSync('scripts/oracle.sh', [area], {stdio: 'inherit'}); }
	if (load) await page.evaluate(async area => { window.o = await import(`/oracle/${area}.js`); }, area); };
export const done = async () => { await browser.close(); server.close(); process.exit(failed ? 1 : 0); };
