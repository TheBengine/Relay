// SPDX-License-Identifier: AGPL-3.0-or-later
// Bundles the original controls with our scenes, without the original's own build:
//   node build.mjs <out.js>
// Runs from the folder in which package.json is installed (see ../run.sh).
import fs from 'node:fs';
import path from 'node:path';
import {createRequire} from 'node:module';
import {fileURLToPath} from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url)), kit = process.env.RW_HOME, home = process.env.GALLERY_HOME;
const esbuild = createRequire(home + '/')('esbuild');
const app = kit + '/src/fluxer_app/src', packages = kit + '/src/packages';
const find = (p) => ['', '.ts', '.tsx', '.js', '/index.ts', '/index.tsx', '/src'].map((e) => p + e).find((f) => fs.existsSync(f) && fs.statSync(f).isFile());

// The class names of the built window, from the table the Rust side uses.
const classes = {}, files = {}; let mod, m;
for (const line of fs.readFileSync(here + '/../../crates/css/src/lib.rs', 'utf8').split('\n')) {
	if ((m = line.match(/^\/\/\/ `(src\/.*\.module\.css)`/))) mod = classes[m[1]] = {};
	else if ((m = line.match(/pub const (\w+_PNG): &str = "(.*)"/))) files[m[1]] = m[2];
	else if ((m = line.match(/pub const (?:r#)?(\w+): &str = "(.*)"/)) && mod) mod[m[1]] = m[2];
}
const done = {done: true}, missing = new Set();
const gone = (what) => (missing.add(what), {path: what, namespace: 'gone'});
const from = (root) => (a) => { const f = find(root + '/' + a.path.replace(/^@\w+\//, '')); return f ? {path: f} : gone(a.path); };
const empty = ['mp3', 'ogg', 'wav', 'woff2', 'avif', 'jpg', 'png', 'webp', 'gif', 'webm', 'mp4', 'wasm', 'onnx'];
const british = () => {
	const catalogue = fs.readFileSync(app + '/features/i18n/locales/en-GB/messages.po', 'utf8'), all = {};
	const text = (part) => part.trim().split('\n').map((line) => JSON.parse(line)).join('');
	for (const [, id, said] of catalogue.matchAll(/^msgid ((?:".*"\n)+)msgstr ((?:".*"\n)+)/gm)) if (text(id) && text(said) !== text(id)) all[text(id)] = text(said);
	return all;
};
const result = await esbuild.build({
	entryPoints: [here + '/index.tsx'], outfile: process.argv[2], bundle: true, format: 'esm', target: 'es2022', jsx: 'automatic',
	logLevel: 'error', tsconfigRaw: '{}', metafile: true, nodePaths: [home + '/node_modules'],
	define: {'process.env.NODE_ENV': '"production"', 'import.meta.env.PROD': 'true', 'import.meta.env.DEV': 'false', 'import.meta.env.MODE': '"production"', 'import.meta.env.BUILD_VERSION': '"0"', 'import.meta.env.BUILD_CHANNEL': '"stable"'},
	loader: {'.svg': 'dataurl', ...Object.fromEntries(empty.map((e) => ['.' + e, 'empty']))},
	plugins: [{name: 'window', setup(b) {
		// What stands in a message but belongs to other areas: a box that says what it was given.
		b.onResolve({filter: /\/(MessageActionBar|MessageAttachments|PreloadableUserPopout|EditingMessageInput|MessageReactions|Poll|CrosspostPublishNudge)$/}, (a) => /channel\/components\/[A-Z]\w+\.tsx$|MessageComponentUtils/.test(a.importer) ? {path: here + '/stand_ins.tsx'} : undefined);
		// What a message's bar and menu ask other areas for.
		b.onResolve({filter: /\/(WebSearchMenuItems|TranslateMenuItems|ThreadNavigation|ReportActionUtils)$/}, (a) => /\/(MessageActionBar|MessageActionMenu|MessageContextMenu)\.tsx$/.test(a.importer) ? {path: here + '/stand_ins.tsx'} : undefined);
		b.onResolve({filter: /^@app\//}, from(app));
		b.onResolve({filter: /^@fluxer\//}, from(packages));
		b.onResolve({filter: /^@pkgs\//}, from(kit + '/src/fluxer_app/pkgs'));
		b.onResolve({filter: /^british-texts$/}, () => ({path: 'british', namespace: 'british'}));
		b.onLoad({filter: /./, namespace: 'british'}, () => {
			const texts = fs.readFileSync(app + '/features/i18n/locales/en-GB/messages.po', 'utf8'), said = {};
			const read = (lines) => JSON.parse('"' + lines.replace(/^"|"$/gm, '').replace(/\n/g, '') + '"');
			for (const [, id, to] of texts.matchAll(/^msgid ((?:".*"\n)+)msgstr ((?:".*"\n?)+)/gm)) if (id !== to && read(to)) said[read(id)] = read(to);
			return {contents: JSON.stringify(said), loader: 'json'};
		});
		b.onResolve({filter: /^@lingui\/(core|react)\/macro$/}, () => ({path: here + '/macro.tsx'}));
		// The texts the present window says in British English.
		b.onResolve({filter: /^british-texts$/}, (a) => ({path: a.path, namespace: 'british'}));
		b.onLoad({filter: /.*/, namespace: 'british'}, () => ({loader: 'json', contents: JSON.stringify(british())}));
		b.onResolve({filter: /^all-scenes$/}, (a) => ({path: a.path, namespace: 'all'}));
		b.onLoad({filter: /.*/, namespace: 'all'}, () => ({resolveDir: here + '/scenes', contents: fs.readdirSync(here + '/scenes').filter((f) => f.endsWith('.tsx')).map((f) => `import './${f}';`).join('\n')}));
		// The library that colours code is the one of our side, in its own worker.
		b.onResolve({filter: /^@arborium\/arborium$/}, () => ({path: '/assets/highlight/arborium.js', external: true}));
		// One React for all, and nothing but a stand-in for what is not installed (LiveKit, formulas, ...).
		b.onResolve({filter: /^[^./]/}, async (a) => {
			if (a.pluginData?.done || a.kind === 'entry-point') return;
			const own = await b.resolve(a.path, {resolveDir: /^react(-dom)?(\/|$)/.test(a.path) ? home : a.resolveDir, kind: a.kind, importer: a.importer, pluginData: done});
			return own.errors.length ? gone(a.path) : own;
		});
		b.onLoad({filter: /.*/, namespace: 'gone'}, () => ({loader: 'js', contents: 'module.exports = new Proxy(function(){}, {get: (t, k) => k === "__esModule" ? false : k === "prototype" ? t.prototype : module.exports, apply: () => module.exports, construct: () => module.exports, getPrototypeOf: () => module.exports});'}));
		b.onLoad({filter: /ArboriumHighlightWorkerClient\.ts$/}, (a) => ({loader: 'ts', contents: fs.readFileSync(a.path, 'utf8')
			.replace(/new URL\([^)]*ArboriumHighlightWorker\.ts'[^)]*\)/, "'/assets/highlight/worker.js'").replace("{name: 'arborium", "{type: 'module', name: 'arborium").replaceAll('highlightedHtml', 'html')}));
		// The parser is needed at once; other wasm stays out.
		b.onLoad({filter: /markdown_parser\.wasm$/}, (a) => ({contents: `export default 'data:application/wasm;base64,${fs.readFileSync(a.path, 'base64')}'`}));
		b.onLoad({filter: /\.module\.css$/}, (a) => ({loader: 'js', contents: 'export default ' + JSON.stringify(classes['src/' + path.relative(app, a.path)] ?? {})}));
		b.onLoad({filter: /\/media\/.*\.png$/}, (a) => ({loader: 'js', contents: 'export default ' + JSON.stringify(files[a.path.split('/media/')[1].replace(/\W/g, '_').toUpperCase()])}));
		b.onLoad({filter: /\.css$/}, () => ({contents: '', loader: 'js'}));
	}}],
}).catch(() => process.exit(1));
if (process.argv.includes('--missing')) console.log([...missing].join('\n'));
console.log(`original: ${Object.keys(result.metafile.inputs).length} files`);
