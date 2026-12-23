// The lists, the search and the counting of emojis, in Rust and in the source, given the same made up accounts:
//   node tests-emoji/run.mjs [rounds] [seed]
import fs from 'node:fs'; import path from 'node:path'; import {createRequire} from 'node:module'; import {fileURLToPath, pathToFileURL} from 'node:url'; import {spawnSync} from 'node:child_process';
const here = path.dirname(fileURLToPath(import.meta.url)), home = process.env.RW_HOME ?? '/tmp/rw/kit', app = home + '/src/fluxer_app/src', packages = home + '/src/packages';
const {build} = createRequire(home + '/oracle/package.json')('esbuild');
const rounds = +(process.argv[2] ?? 200); let seed = +(process.argv[3] ?? 7);
const real = /^@app\/(features\/(emoji\/(state|types)\/(Emoji|EmojiPicker|EmojiSearchIndex|UsageFrecency|EmojiTypes)$|expressions\/(models\/GuildEmoji|state\/GuildExpressionTabCache|utils\/(ExpressionPermissionUtils|UnicodeEmojis|EmojiCodepointUtils))|messaging\/utils\/RegexUtils|app\/utils\/LimitUtils)|lib\/list\/CompareStrings|media\/data\/)/;
const nothing = `const f = function () {}; const any = new Proxy(f, {get: (t, k) => k === Symbol.toPrimitive ? () => '' : k === 'then' || k === '__esModule' ? undefined : k === 'default' ? any : any, apply: () => undefined, construct: () => any}); export default any;`;
const around = {
	around: `export const fields = {}, guildList = {guilds: []};`,
	'lodash/isEqual': `export default (a, b) => JSON.stringify(a) === JSON.stringify(b);`,
	'@lingui/core': `export const i18n = {_: d => d.message};`,
	'@lingui/core/macro': `export const msg = d => d;`,
	'@app/features/user/state/SyncedField': `import {fields} from 'around'; export const makeSyncedField = async (store, config) => { fields[config.field] = config; };`,
	'@app/features/platform/utils/MobXPersistence': `export const makePersistent = async () => {};`,
	'@app/features/platform/utils/StoreInitialization': `export const initializeStore = (store, run) => { run(); };`,
	'@app/features/guild/state/GuildList': `import {guildList} from 'around'; export default guildList;`,
	'@app/features/app/state/Initialization': `export default {isStale: false};`,
	'@app/features/app/utils/LimitResolverAdapter': `export const LimitResolver = {resolve: ({fallback}) => fallback};`,
	'@app/features/permissions/state/Permission': `export default {can: () => false};`,
	'@app/features/permissions/utils/PermissionUtils': `export const formatPermissionLabel = () => '';`,
	'@app/features/premium/utils/PremiumUtils': `export const shouldShowPremiumFeatures = () => false, getPremiumProductName = () => '';`,
	'@app/features/expressions/utils/CustomEmojiImageUrl': `export const buildCustomEmojiURL = () => '';`,
	'@app/features/expressions/utils/EmojiUtils': `export const getEmojiURL = () => null;`,
};
const find = base => ['', '.tsx', '.ts', '/index.ts'].map(end => base + end).find(file => fs.existsSync(file) && fs.statSync(file).isFile());
fs.mkdirSync('target/oracle', {recursive: true});
await build({entryPoints: [here + '/original.ts'], outfile: 'target/oracle/emoji.mjs', bundle: true, format: 'esm', mainFields: ['module', 'main'], target: 'es2022', logLevel: 'error', nodePaths: [home + '/oracle/node_modules', home + '/libs'], define: {'process.env.NODE_ENV': '"production"', 'import.meta.env': '{}'}, plugins: [{name: 'source', setup(b) {
	b.onResolve({filter: /^(@|(around|lodash.isEqual)$)/}, ({path: name}) => {
		if (around[name]) return {path: name, namespace: 'around'};
		if (name.startsWith('@fluxer/')) { const file = find(packages + name.slice(7)); if (file && !/schema/.test(name)) return {path: file}; }
		if (real.test(name)) return {path: find(app + name.slice(4))};
		return {path: name, namespace: 'nothing'};
	});
	b.onLoad({filter: /.*/, namespace: 'around'}, ({path: name}) => ({contents: around[name], loader: 'js', resolveDir: here}));
	b.onLoad({filter: /.*/, namespace: 'nothing'}, ({path: name}) => { const file = name.startsWith('@app/') && find(app + name.slice(4)), text = file ? fs.readFileSync(file, 'utf8') : 'export const EmojiPickerStateSchema, EmojiStateSchema, BicycleIcon, BowlFoodIcon, FlagIcon, GameControllerIcon, HeartIcon, LeafIcon, MagnetIcon, SmileyIcon';
		const names = new Set([...text.matchAll(/export (?:async )?(?:const|let|function|class|enum) (\w+(?:, \w+)*)/g)].flatMap(m => m[1].split(', '))); return {contents: nothing + `export {${[...names].map(n => 'any as ' + n)}};`, loader: 'js'}; });
}}]});
const source = await import(pathToFileURL(path.resolve('target/oracle/emoji.mjs')));
await new Promise(done => setTimeout(done, 20));

// ---- made up accounts ----
const random = () => { seed = (seed * 1103515245 + 12345) % 2147483648; return seed / 2147483648; };
const below = n => Math.floor(random() * n), one = all => all[below(all.length)], some = (n, make) => Array.from({length: below(n + 1)}, make);
const now = Date.now(), day = 86400000, unicode = source.UnicodeEmojis.all();
const words = ['blob', 'Blob', 'BLOB', 'cat', 'catJam', 'cat_jam', 'heart', 'Heart', 'thumbsup', 'pepe', 'pepeLaugh', 'LUL', 'party_parrot', 'x', 'smile', 'BlobCats', 'ÆbleGrød', 'a1', 'fire', '100'];
const emojis = some(60, () => ({id: String(900000000000000000n + BigInt(below(4000))), name: one(words), animated: random() < 0.3}));
const at = () => random() < 0.1 ? now - below(4) * 1000 : now - 5000 - below(100) * day - below(3) * 1000;
const key = () => random() < 0.6 ? 'unicode:' + one(random() < 0.4 ? one(unicode).names : ['thumbsup', '+1', 'heart', 'tada', 'thumbs_up', 'nothing_of_that_name']) : random() < 0.9 ? `custom:${one(['', '11', '12'])}:${emojis.length ? one(emojis).id : 5}` : one(['custom:5', 'odd', '', 'custom:1:x', 'x'.repeat(257)]);
const usage = most => Object.fromEntries(some(most, () => { const uses = some(12, at); return [key(), [below(40), random() < 0.8 ? Math.max(0, ...uses) : 0, uses]]; }));
const picker = (most = 30) => ({usage: usage(random() < 0.05 ? 160 : most), reactionUsage: usage(random() < 0.3 ? 0 : most), favorites: some(12, key), collapsed: some(4, () => one(['people', 'nature', '11', '']))});
const pending = from => some(10, () => { const known = Object.entries(from).filter(([, s]) => s[2].length); if (known.length && random() < 0.6) { const [k, s] = one(known); return {key: k, at: one(s[2])}; } return random() < 0.1 ? {key: 5, at: 'x'} : {key: key(), at: at()}; });
const cases = [];
for (let round = 0; round < rounds; round++) {
	const incoming = picker(), local = random() < 0.5 ? picker() : {...incoming, usage: {...incoming.usage, ...usage(4)}, favorites: some(3, key)};
	cases.push(['sync', {local, incoming, uses: pending(incoming.usage), reactions: pending(incoming.reactionUsage)}]);
	cases.push(['rank', {usage: usage(30), now, formula: one(['general', 'reaction'])}]);
	if (round % 4 === 0) {
		const ids = ['11', '12', '13'].slice(0, below(4)), seen = new Set();
		const guilds = ids.map(id => ({id, emojis: some(25, () => one(emojis.length ? emojis : [{id: '900000000000000001', name: 'blob', animated: false}])).filter(e => !seen.has(e.id) && seen.add(e.id))}));
		const query = () => { const name = one(random() < 0.5 ? words : one(unicode).names), from = below(name.length); return one(['', ':', '  ']) + (random() < 0.4 ? name : name.slice(from, from + 1 + below(4))) + one(['', ':', '', ' ']); };
		cases.push(['store', {guilds, here: ids.length && random() < 0.8 ? one(ids) : null, picker: picker(), queries: [...some(10, query), one(['', '+1', '-1', '!', '?', '_', '-', 'flag dk', 'S', 'æble'])], skin: one(['', '🏻', '🏽', '🏿']), shortcodes: some(8, () => one(words) + one(['', '~1', '~2']))}]);
	}
}
// The order of the keys counts, and Rust would sort those of an object.
const ordered = (key, value) => (key === 'usage' || key === 'reactionUsage') ? Object.entries(value) : value;
fs.writeFileSync('target/oracle/emoji.json', JSON.stringify(cases.map(([kind, given]) => ({kind, given: JSON.parse(JSON.stringify(given, ordered)), wanted: source[kind](given)}))));
const tested = spawnSync('cargo', ['test', '-q', '-p', 'state', '--lib', 'emoji::compared', '--', '--nocapture'], {env: {...process.env, EMOJI_CASES: path.resolve('target/oracle/emoji.json')}, stdio: 'inherit'});
process.exit(tested.status ?? 1);
