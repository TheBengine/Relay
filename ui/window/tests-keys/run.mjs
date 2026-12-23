// The shortcuts of the Rust window and of the source, each in its own page of headless Chromium, are given the same own
// shortcuts, the same situations and the same keys, and must answer the same:
//   scripts/build.sh tests-keys && node tests-keys/run.mjs [rounds] [seed]
import fs from 'node:fs'; import path from 'node:path'; import {createRequire} from 'node:module'; import {fileURLToPath} from 'node:url';
const here = path.dirname(fileURLToPath(import.meta.url)), home = process.env.RW_HOME ?? '/tmp/rw/kit', app = home + '/src/fluxer_app/src', packages = home + '/src/packages';
const {chromium} = createRequire(process.env.NODE_PATH ? process.env.NODE_PATH + '/' : import.meta.url)('playwright'), {build} = createRequire(home + '/oracle/package.json')('esbuild');
const rounds = +(process.argv[2] ?? 300); let seed = +(process.argv[3] ?? 7), system = 'Windows';

// ---- the source, with only these files of its own ----
const real = /^@app\/(features\/(\w+\/utils\/\w*MessageDescriptors|input\/(state|utils)\/|app\/keybindings\/|ui\/utils\/(AppZoomKeybindUtils|NativeUtils)|platform\/utils\/(FullscreenMediaUtils|PlatformHelpers|StoreInitialization|RandomUuid)|platform\/(state\/AppStorageKeys|types\/Browser))|relay\/host\/RelayKeybinds)/;
const nothing = `const f = function () {}; const any = new Proxy(f, {get: (t, k) => k === Symbol.toPrimitive ? () => '' : k === 'then' || k === '__esModule' ? undefined : k === 'default' ? any : any, apply: () => undefined, construct: () => any}); export default any;`;
const around = {
	around: `import {observable} from 'mobx'; export const now = {}; export const NavigationState = observable({pathname: '/channels/@me', context: 'dm'});`,
	'@lingui/core/macro': `export const msg = d => typeof d === 'string' ? {message: d} : d; export const t = msg;`,
	'@app/features/navigation/state/Navigation': `export {NavigationState as default} from 'around';`,
	'@app/features/navigation/state/SelectedChannel': `import {now} from 'around'; export default {currentChannelId: null, selectedChannelIds: new Map()};`,
	'@app/features/navigation/state/SelectedGuild': `export default {selectedGuildId: null, lastSelectedGuildId: null};`,
	'@app/features/channel/state/Channels': `export default {getChannel: () => undefined, dmChannels: [], getGuildChannels: () => []};`,
	'@app/features/messaging/state/MessageFocus': `export default {getFocusedMessage: () => null, getFocusedChannel: () => null};`,
	'@app/features/ui/state/KeyboardMode': `import {now} from 'around'; export default {get keyboardModeEnabled() { return now.keyboard === true; }};`,
	'@app/features/voice/state/PresentedIncomingCall': `import {now} from 'around'; export default {get channelId() { return now.ringing ? '7' : null; }};`,
	'@app/features/voice/state/VoiceCallFullscreen': `import {now} from 'around'; export default {get isActive() { return now.fullscreen === true; }};`,
	'@app/features/app/state/RuntimeConfig': `export default {getSnapshotOrNull: () => ({features: {self_hosted: true}}), isSelfHosted: () => true, dmPickerAvailable: true, singleCommunityEnabled: false, directMessagesDisabled: false};`,
	'@app/features/read_state/state/ReadStates': `export default {hasUnread: () => false, getMentionCount: () => 0, getChannelIds: () => [], isUnreadOrMentioned: () => false, getOldestUnreadJumpTargetId: () => null};`,
	'@app/features/boot_state/BootReveal': `export const afterBootReveal = task => (task(), () => {});`,
	'@app/features/auth/state/AccountHandoffCapture': `export const isAccountHandoffArrival = () => false;`,
	'@app/features/ui/utils/ElectronRuntime': `export const isElectron = () => false, hasUnavailableElectronNativeContext = () => false;`,
	'@app/features/platform/state/PersistentStorage': `export default {getItem: k => localStorage.getItem(k), setItem: (k, v) => localStorage.setItem(k, v), removeItem: k => localStorage.removeItem(k)};`,
	'@app/features/platform/utils/MobXPersistence': `import {runInAction} from 'mobx'; export const awaitHydration = async () => {}; export const makePersistent = async (store, name, fields) => { const kept = JSON.parse(localStorage.getItem(name) ?? '{}'); runInAction(() => { for (const f of fields) if (f in kept) store[f] = kept[f]; }); };`,
};
const find = base => ['', '.tsx', '.ts', '/index.ts'].map(end => base + end).find(file => fs.existsSync(file) && fs.statSync(file).isFile());
const commands = [...fs.readFileSync(app + '/features/input/state/input_keybind/KeybindCommands.ts', 'utf8').match(/KEYBIND_COMMAND_VALUES = [^\]]*/)[0].matchAll(/'(\w+)'/g)].map(m => m[1]);
fs.mkdirSync('target/oracle', {recursive: true});
await build({entryPoints: [here + '/original.ts'], outfile: 'target/oracle/keys.js', bundle: true, format: 'esm', target: 'es2022', logLevel: 'error', nodePaths: [home + '/oracle/node_modules', home + '/libs'], define: {'process.env.NODE_ENV': '"production"', 'import.meta.env': '{}', KEYBIND_COMMANDS: JSON.stringify(commands)}, plugins: [{name: 'source', setup(b) {
	b.onResolve({filter: /^(@|(around|react|bowser)$)/}, ({path: name}) => {
		if (around[name]) return {path: name, namespace: 'around'};
		if (name.startsWith('@fluxer/')) { const file = find(packages + name.slice(7)); if (file && !/schema/.test(name)) return {path: file}; }
		if (real.test(name)) return {path: find(app + name.slice(4))};
		return {path: name, namespace: 'nothing'};
	});
	b.onLoad({filter: /.*/, namespace: 'around'}, ({path: name}) => ({contents: around[name], loader: 'js', resolveDir: here}));
	b.onLoad({filter: /.*/, namespace: 'nothing'}, ({path: name}) => { const file = name.startsWith('@app/') && find(app + name.slice(4)), text = file ? fs.readFileSync(file, 'utf8') : 'export const create, KeybindSettingsSchema';
		const names = new Set([...text.matchAll(/export (?:async )?(?:const|let|function|class|enum) (\w+(?:, \w+)*)/g)].flatMap(m => m[1].split(', '))); return {contents: nothing + `export {${[...names].map(n => 'any as ' + n)}};`, loader: 'js'}; });
}}]});

// ---- two pages ----
const file = at => at === '/original.js' ? 'target/oracle/keys.js' : 'dist/tests-keys' + at;
const html = `<!doctype html><body><input id="input"><input type="checkbox" id="tick"><textarea id="composer" data-channel-textarea></textarea><textarea id="full" data-channel-textarea>text</textarea>
<div role="dialog" aria-modal="true"><button id="modal">x</button><input id="modal-input"></div><div data-quick-switcher-modal="true" role="dialog" aria-modal="true"><button id="switcher">x</button></div><div data-popout-key="1"><button id="popout">x</button></div><button id="button">x</button></body>`;
const browser = await chromium.launch(), errors = [];
const open = async (rust, kept) => {
	const context = await browser.newContext({locale: 'en-US'}), page = await context.newPage();
	page.on('pageerror', e => errors.push((rust ? 'rust ' : 'source ') + e.stack)); page.on('console', m => m.type() === 'error' && errors.push((rust ? 'rust ' : 'source ') + m.text()));
	await page.route('**/*', r => { const at = new URL(r.request().url()).pathname; return /js$|wasm$/.test(at) ? r.fulfill({contentType: at.endsWith('wasm') ? 'application/wasm' : 'text/javascript', body: fs.readFileSync(file(at))}) : r.fulfill({contentType: 'text/html', body: at === '/' ? html : ''}); });
	await page.addInitScript(platform => { Object.defineProperty(navigator, 'userAgentData', {value: {platform}}); Object.defineProperty(navigator, 'platform', {value: {macOS: 'MacIntel', Windows: 'Win32', Linux: 'Linux x86_64'}[platform]}); }, system);
	await page.goto('http://127.0.0.1/');
	await page.evaluate(async ([rust, kept]) => {
		for (const [k, v] of Object.entries(kept)) localStorage.setItem(k, v);
		const pads = window.pads = []; navigator.getGamepads = () => pads;
		window.t = await import(rust ? '/tests_keys.js' : '/original.js'); if (rust) await t.default();
		await t.boot(); await new Promise(r => setTimeout(r, 30));
		const ids = []; window.told = () => { let all = t.told(); ids.forEach((id, i) => { all = all.replaceAll(id, 'own' + i); }); return all; };
		// Listening anew lets go of keys still held: the source does so after any change, the Rust window after one that matters.
		window.own = async json => { const made = JSON.parse(t.customs(json)); await new Promise(r => setTimeout(r, 2)); t.suspend(true); t.suspend(false); const last = told(); ids.splice(0, ids.length, ...made); return last; };
		window.asked = () => { let all = t.answers(); ids.forEach((id, i) => { all = all.replaceAll(id, 'own' + i); }); return JSON.parse(all); };
		let bubbled; for (const kind of ['keydown', 'keyup', 'mousedown', 'mouseup']) document.body.addEventListener(kind, () => { bubbled = true; });
		window.act = steps => steps.map(([kind, at, init]) => {
			bubbled = false; if (kind === 'blur') { window.dispatchEvent(new Event('blur')); return ['blur', told()]; }
			const on = at === 'body' ? document.body : document.getElementById(at); if (kind === 'keydown') on.focus?.(); if (at === 'body') document.activeElement?.blur?.();
			const event = new (kind.startsWith('key') ? KeyboardEvent : MouseEvent)(kind, {bubbles: true, cancelable: true, composed: true, ...init}); on.dispatchEvent(event); return [event.defaultPrevented, bubbled, told()]; });
	}, [rust, kept]);
	return page;
};
// Without what JSON of one side leaves out and the other writes as null or false.
const plain = v => Array.isArray(v) ? v.map(plain) : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).filter(([, v]) => v !== null && v !== false && v !== undefined).sort(([a], [b]) => a < b ? -1 : 1).map(([k, v]) => [k, plain(v)])) : v ?? null;
let failed = 0; const same = (a, b, what) => { const [x, y] = [a, b].map(v => JSON.stringify(plain(v))); if (x === y) return true; failed++; let i = 0; while (x[i] === y[i]) i++; console.log(`FAIL ${what}\n     rust   ...${x.slice(Math.max(0, i - 160), i + 160)}\n     source ...${y.slice(Math.max(0, i - 160), i + 160)}`); return false; };
const both = async (pages, f, arg) => Promise.all(pages.map(p => p.evaluate(f, arg)));

const kept = {
	fresh: {},
	'an older version': {'Keybind:globalDefaultMigration:v1': '1', Keybind: JSON.stringify({customKeybinds: [
		{id: 'a', action: 'chat_upload', combo: {key: ''}, enabled: true}, {id: 'b', action: 'voice_toggle_mute', combo: {key: 'm', code: 'KeyM', ctrlOrMeta: true, global: true}, enabled: true}, {id: 'c', action: 'gone_since', combo: {key: 'x'}, enabled: true},
		{id: 'd', action: 'voice_toggle_deafen', combo: {key: ''}, enabled: true}, {id: 'e', action: 'voice_toggle_deafen', combo: {key: '', global: true}, enabled: true}], transmitMode: 'voice_push_to_talk', pushToTalkReleaseDelay: 20, syncAcrossDevices: false, disableBuiltinKeybinds: false, __mps__: {version: 5}})},
	'the oldest': {Keybind: JSON.stringify({customKeybinds: [{id: 'a', action: 'voice_toggle_mute', combo: {key: 'm', alt: true}, enabled: true}, {id: 'b', action: 'nav_channel_next', combo: {key: 'j', alt: true}, enabled: false}, {id: 'c', action: null, combo: {key: 'q'}, enabled: true}, {id: 'd', action: 'system_switch_account_next', combo: {key: 'F7'}, enabled: true}], transmitMode: 'voice_activity', pushToTalkReleaseDelay: 200, syncAcrossDevices: false, disableBuiltinKeybinds: true, __mps__: {version: 5}})},
};
for (system of ['macOS', 'Linux', 'Windows']) for (const [name, stored] of Object.entries(kept)) { const pages = [await open(true, stored), await open(false, stored)], [a, b] = await both(pages, () => asked()); if (same(a, b, `${system}, started with ${name}`)) console.log(`ok   ${system}, started with ${name}: ${a.defaults.length} defaults, ${a.customs.length} own`); await Promise.all(pages.map(p => p.context().close())); }

const rnd = n => (seed = seed * 48271 % 2147483647) % n, one = all => all[rnd(all.length)], maybe = n => rnd(n) === 0;
const signs = {'/': ['Slash', 191], ',': ['Comma', 188], '.': ['Period', 190], '-': ['Minus', 189], '=': ['Equal', 187], '+': ['Equal', 187], '[': ['BracketLeft', 219], ']': ['BracketRight', 221], '?': ['Slash', 191], ' ': ['Space', 32], Escape: ['Escape', 27], Enter: ['Enter', 13], Tab: ['Tab', 9], PageUp: ['PageUp', 33], PageDown: ['PageDown', 34], Home: ['Home', 36], ArrowUp: ['ArrowUp', 38], ArrowDown: ['ArrowDown', 40], ArrowLeft: ['ArrowLeft', 37], ArrowRight: ['ArrowRight', 39], Backspace: ['Backspace', 8], F6: ['F6', 117], F10: ['F10', 121], F1: ['F1', 112], 'æ': ['Semicolon', 186], 'ф': ['KeyA', 65], Control: ['ControlLeft', 17], Alt: ['AltLeft', 18], Shift: ['ShiftLeft', 16], Meta: ['MetaLeft', 91]};
for (const c of 'abcdefghijklmnopqrstuvwxyz') signs[c] = ['Key' + c.toUpperCase(), c.toUpperCase().charCodeAt()]; for (const c of '0123456789') signs[c] = ['Digit' + c, 48 + +c];
const keys = Object.keys(signs), held = many => ({ctrlKey: maybe(many ? 2 : 4), altKey: maybe(many ? 2 : 4), shiftKey: maybe(3), metaKey: maybe(12)});
const press = ([key, h, code]) => ({key: h.shiftKey && /^[a-z]$/.test(key) ? key.toUpperCase() : key, code: code ?? signs[key]?.[0] ?? key, keyCode: signs[key]?.[1] ?? 0, which: signs[key]?.[1] ?? 0, ...h});
for (system of ['macOS', 'Linux', 'Windows']) {
const start = [await open(true, {}), await open(false, {})]; let events = 0, told = 0;
const [first] = await both(start, () => asked()), actions = first.each.map(e => e[0]), known = first.defaults.filter(d => d.combo.key).map(d => d.combo);
const combo = () => { const key = one(keys), mods = {ctrlOrMeta: maybe(3), ctrl: maybe(6), alt: maybe(3), shift: maybe(3), meta: maybe(12)}, c = {key: '', global: one([true, false, undefined]), enabled: true};
	for (const [k, v] of Object.entries(mods)) if (v) c[k] = true;
	switch (rnd(8)) { case 0: return {key: ''}; case 1: return {...c, mouseButton: one([1, 3, 4])}; case 2: return {...c, gamepadButton: rnd(3)}; case 3: return {key: one(['Control', 'Alt', 'Shift']), modifierOnly: true, ...one([{ctrl: true}, {alt: true}, {shift: true}, {ctrl: true, shift: true}, {ctrlOrMeta: true}]), bothSides: maybe(4) || undefined}; case 4: return {...one(known)}; case 5: return {...c, key, enabled: false}; default: return {...c, key, code: maybe(3) ? undefined : signs[key][0]}; } };
const hold = ['voice_push_to_talk', 'voice_push_to_talk_priority', 'voice_push_to_mute', 'voice_priority_vad'];
for (let round = 0; round < rounds && failed < 5 && !errors.length; round++) {
	const from = seed, setup = {disableBuiltin: maybe(8), ptt: maybe(2), customs: Array.from({length: rnd(6)}, () => ({action: one([one(actions), one(actions), one(hold), null]), combo: combo(), enabled: !maybe(8)}))};
	const [p, q] = await both(start, s => own(s), JSON.stringify(setup)); same(p, q, `round ${round}, seed ${from}: let go of the last round's`); const [a, b] = await both(start, () => asked()); if (!same(a, b, `round ${round}, seed ${from}: answers for ${JSON.stringify(setup)}`)) continue;
	const now = {}; for (const name of ['keyboard', 'ringing', 'fullscreen', 'away']) if (maybe(name === 'away' ? 12 : 4)) now[name] = true; if (maybe(4)) now.muted = one(actions);
	await both(start, s => t.set(s), JSON.stringify(now)); const suspended = maybe(15); if (suspended) await both(start, () => t.suspend(true));
	const steps = [], own = setup.customs.filter(c => c.enabled).map(c => c.combo), at = () => one(['body', 'body', 'button', 'input', 'tick', 'composer', 'full', 'modal', 'modal-input', 'switcher', 'popout']);
	const like = c => [c.key || 'a', {ctrlKey: Boolean(c.ctrl || c.ctrlOrMeta), altKey: Boolean(c.alt), shiftKey: Boolean(c.shift), metaKey: Boolean(c.meta)}, c.code];
	for (let i = 0; i < 25; i++) { const target = at(), c = own.length && maybe(2) ? one(own) : one(known), what = maybe(4) ? [one(keys), held()] : like(c), init = press(what);
		if (c.mouseButton != null || maybe(10)) { const m = {button: c.mouseButton ?? 1, ...(maybe(4) ? held() : what[1])}; steps.push(['mousedown', target, m]); if (!maybe(4)) steps.push(['mouseup', target, m]); continue; }
		steps.push(['keydown', target, init]); if (maybe(4)) steps.push(['keydown', target, {...init, repeat: true}]); if (maybe(8)) steps.push(['keydown', target, init]); if (maybe(20)) steps.push(['blur']);
		if (c.modifierOnly) steps.push(['keydown', target, {...init, key: 'Shift', code: 'ShiftRight', keyCode: 16, shiftKey: true}], ['keyup', target, {...init, key: 'Shift', code: 'ShiftRight', keyCode: 16}]);
		if (!maybe(6)) steps.push(['keyup', target, maybe(5) ? {...init, ctrlKey: false, altKey: false, shiftKey: false} : init]); }
	const [x, y] = await both(start, s => act(s), steps); events += steps.length; told += x.filter(s => s.at(-1) !== '[]').length;
	x.every((s, i) => same(s, y[i], `round ${round}, seed ${from}, step ${i}: ${JSON.stringify(steps[i])}\n     before ${JSON.stringify(steps.slice(0, i).map((s, j) => [...s, x[j]]).filter((s, j) => j > i - 3 || s[2]?.code === steps[i][2]?.code))}\n     in ${JSON.stringify({now, setup, suspended})}`));
	if (own.some(c => c.gamepadButton != null)) for (const buttons of [[1, 0, .6], [0, 1, .4], null]) { const [g, h] = await both(start, async b => { pads.splice(0, 1, ...(b ? [{buttons: b.map(value => ({pressed: value === 1, value}))}] : []));
		if (window.GamepadButton) for (const pad of pads) for (const it of pad.buttons) Object.setPrototypeOf(it, Object.create(GamepadButton.prototype, {pressed: {value: it.pressed}, value: {value: it.value}})); if (window.Gamepad) for (const pad of pads) { const {buttons} = pad; pads[pads.indexOf(pad)] = Object.create(Gamepad.prototype, {buttons: {value: buttons}}); }
		window.dispatchEvent(new Event(b ? 'gamepadconnected' : 'gamepaddisconnected')); await new Promise(r => setTimeout(r, 130)); return told(); }, buttons); same(g, h, `round ${round}, seed ${from}: gamepad ${JSON.stringify(buttons)} in ${JSON.stringify({now, setup})}`); }
	if (suspended) await both(start, () => t.suspend(false)); await both(start, () => t.set('{}'));
}
console.log(`${failed ? 'FAIL' : 'ok  '} ${system}: ${events} events in ${rounds} rounds, ${told} of them did something`); await Promise.all(start.map(p => p.context().close()));
}
if (errors.length) { failed++; console.log(errors.slice(0, 5).join('\n').slice(0, 3000)); }
await browser.close(); process.exit(failed ? 1 : 0);
