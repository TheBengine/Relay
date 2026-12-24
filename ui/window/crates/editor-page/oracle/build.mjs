// node build.mjs [out]: bundles the real composer (TypeScript + Lexical sources) with stubs for Relay state.
import fs from 'node:fs'; import path from 'node:path'; import {createRequire} from 'node:module';
const T = process.env.EDITOR_TOOLS ?? '/tmp/ed', esbuild = createRequire(T + '/')('esbuild');
const K = process.env.RW_HOME ?? '/tmp/rw/kit', S = K + '/src/fluxer_app/src', P = K + '/src/packages', L = K + '/libs';
const real = [/^features\/lexical\/(?!composer\/(useAutocomplete|useLexicalAutocomplete|LexicalRichInput|LexicalMessageCommand|ComposerInsertion|nodes\/(ComposerMentionPill|ComposerStandardEmoji$|ComposerCustomEmoji$)))/,
	/^features\/messaging\/utils\/(markdown\/|TextareaSegmentManager|IMEComposition|SilentMessage|ReactionShorthand|AutocompleteTriggerPolicy|SlashCommandUtils)/, /^lib\/(list|react)/, /^features\/platform\/utils\/(RandomUuid|PlatformHelpers)/, /^features\/expressions\/utils\/(EmojiCodepointUtils|UnicodeEmojis|EmojiUtils)/, /^features\/messaging\/utils\/RegexUtils/, /^features\/search\/utils\/Search(QueryParser|TextMatching)/, /^media\/data/];
const stub = {
	'features/app/state/RuntimeConfig': `export default {getSnapshotOrNull: () => ({staticCdnEndpoint: 'https://cdn'})};`,
	'features/platform/types/Env': `export const MODE = 'production';`,
	'features/messaging/utils/DesktopResourceUrl': `export const resolveDesktopDisplayResourceURL = v => v;`,
	'features/messaging/state/ChatInputSettings': `import {observable} from 'mobx'; const s = observable({renderComposerAsPlainText: false}); window.chatInputSettings = s; export default s;`,
	'features/ui/state/MobileLayout': `export default {enabled: false};`,
	'features/ui/focus_ring/FocusRing': `export default ({children}) => children;`,
	'features/platform/utils/AppLogger': `export class Logger { warn(...a){console.warn(...a)} error(...a){console.error(...a)} info(){} debug(){} }`,
	// Where it is placed is compared with the hook itself; page.css puts both toolbars at the same spot.
	'features/app/hooks/useAntiShiftFloating': `const place = {setFloating() {}, state: {isReady: true}, style: {}, updatePosition() {}}; export const useAntiShiftFloating = () => place;`,
	'features/ui/tooltip/Tooltip': `export const Tooltip = ({children}) => children; export const useTooltipPortalRoot = () => document.body;`,
	'features/channel/components/Autocomplete': `import React from 'react'; export const Autocomplete = ({options, selectedIndex, setSelectedIndex, onSelect, listboxId, mainAxisOffset}) => React.createElement('ul', {id: listboxId, 'data-offset': mainAxisOffset}, options.map((name, i) => React.createElement('li', {key: i, id: listboxId + '-option-' + i, 'aria-selected': i === selectedIndex, onMouseEnter: () => setSelectedIndex(i), onMouseDown: e => e.preventDefault(), onClick: () => onSelect(name)}, name)));`,
	'features/channel/components/AutocompleteTypes': `export const getAutocompleteOptionId = (id, i) => id + '-option-' + i;`,
	'features/lexical/composer/nodes/ComposerMentionPill': `import React from 'react'; export const ComposerMentionPill = ({mentionType, mentionId, display}) => React.createElement('span', {className: 'mention', contentEditable: false, 'data-lexical-mention-type': mentionType}, display);`,
	'features/lexical/composer/nodes/ComposerStandardEmoji': `import React from 'react'; export const ComposerStandardEmoji = ({surrogate, url, display}) => React.createElement('span', {className: 'emoji', contentEditable: false, 'aria-label': display}, surrogate);`,
	'features/lexical/composer/nodes/ComposerCustomEmoji': `import React from 'react'; export const ComposerCustomEmoji = ({emojiId, animated, display}) => React.createElement('span', {className: 'custom', contentEditable: false, 'aria-label': display}, emojiId);`,
};
const css = name => { const text = fs.readFileSync(name, 'utf8'), names = new Set([...text.matchAll(/\.([a-zA-Z_][\w-]*)/g)].map(m => m[1])); return `export default ${JSON.stringify(Object.fromEntries([...names].map(n => [n, n])))};`; };
const icons = ['Code', 'EyeSlash', 'TextB', 'TextItalic', 'TextStrikethrough', 'TextUnderline', 'Bicycle', 'BowlFood', 'Flag', 'GameController', 'Heart', 'Leaf', 'Magnet', 'Smiley'].map(name => name + 'Icon');
const find = f => [f, f + '.ts', f + '.tsx', f + '/index.ts', f + '/index.tsx', f + '.js'].find(f => fs.existsSync(f) && fs.statSync(f).isFile());
export const missing = new Set();
const plugin = {name: 'relay', setup(b) {
	b.onResolve({filter: /^@app\//}, a => { const p = a.path.slice(5); if (stub[p]) return {path: p, namespace: 'stub'}; if (/\.css$/.test(p)) return {path: S + '/' + p, namespace: 'css'};
		if (real.some(r => r.test(p))) return {path: find(S + '/' + p)}; missing.add(p + '  <- ' + path.basename(a.importer)); return {path: p, namespace: 'none'}; });
	b.onResolve({filter: /\.wasm$/}, () => ({path: "wasm", namespace: "stub"}));
	b.onResolve({filter: /^@fluxer\//}, a => ({path: find(P + '/' + a.path.slice(8))}));
	b.onResolve({filter: /^@phosphor-icons/}, () => ({path: 'phosphor', namespace: 'stub'}));
	b.onResolve({filter: /^@lingui\//}, () => ({path: 'lingui', namespace: 'stub'}));
	b.onResolve({filter: /^@floating-ui\/react$/}, () => ({path: 'floating', namespace: 'stub'}));
	b.onResolve({filter: /^emoji-table$/}, () => ({path: 'emoji-table', namespace: 'stub'}));
	b.onResolve({filter: /^(lexical|@lexical\/[^/]+)$/}, a => { const dir = L + '/' + a.path, x = JSON.parse(fs.readFileSync(dir + '/package.json')).exports['.']; return {path: path.join(dir, x.source ?? x.import?.source ?? 'src/index.ts')}; });
	b.onResolve({filter: /^@lexical\/[^/]+\/.+/}, a => { const [, pkg, sub] = a.path.match(/^(@lexical\/[^/]+)\/(.+)$/); return {path: find(L + '/' + pkg + '/src/' + sub.replace(/\.js$/, ''))}; });
	b.onLoad({filter: /.*/, namespace: 'css'}, a => ({contents: css(a.path), loader: 'js'}));
	b.onLoad({filter: /.*/, namespace: 'stub'}, a => ({contents: a.path === "wasm" ? `export default "/parser.wasm";` : a.path === 'phosphor' ? `const icon = () => null; export {${icons.map(name => `icon as ${name}`).join(', ')}};` : a.path === 'floating' ? `import {createPortal} from 'react-dom'; export const FloatingPortal = ({root, children}) => createPortal(children, root);` : a.path === "emoji-table" ? "export default [];" : a.path === 'lingui' ? `const f = (m, v) => { let s = typeof m === 'string' ? m : m.message; for (const k in v ?? {}) s = s.replaceAll('{' + k + '}', v[k]); return s; }; export const msg = m => m; export const i18n = {_: f}; export const useLingui = () => ({i18n}); import React from 'react'; export const Plural = ({value, one, other}) => (value === 1 ? one : other).replace('#', value);` : stub[a.path], loader: 'js', resolveDir: T}));
	b.onLoad({filter: /.*/, namespace: 'none'}, a => ({contents: 'module.exports = new Proxy({}, {get: (_, k) => k === "__esModule" ? true : undefined});', loader: 'js'}));
}};
const out = process.argv[2] ?? 'dist';
const r = await esbuild.build({entryPoints: ['entry.tsx', 'tokenize.ts'].map(name => path.join(import.meta.dirname, name)), bundle: true, format: 'esm', outdir: out, plugins: [plugin], nodePaths: [T + '/node_modules'], jsx: 'automatic', target: 'es2022', define: {'process.env.NODE_ENV': '"production"', __DEV__: 'false', 'process.env.LEXICAL_VERSION': '"0"'}, treeShaking: true, metafile: true, logLevel: 'warning', ignoreAnnotations: false, tsconfigRaw: {compilerOptions: {useDefineForClassFields: true, experimentalDecorators: true}}});
console.log([...missing].join('\n'));
const o = r.metafile.outputs[Object.keys(r.metafile.outputs).find(name => name.endsWith('entry.js'))].inputs; console.log(Object.entries(o).filter(([f]) => !/react|node_modules/.test(f)).sort((a, b) => b[1].bytesInOutput - a[1].bytesInOutput).slice(0, 70).map(([f, v]) => String(v.bytesInOutput).padStart(7) + ' ' + f.replace(/.*kit\//, '')).join('\n'));
