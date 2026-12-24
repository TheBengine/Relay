// SPDX-License-Identifier: AGPL-3.0-or-later
// node composer_fixture.mjs [out] [texts] [seed]: runs the composer's own TypeScript over random texts and
// writes one line of JSON per call, `[function, arguments, answer]`. Without arguments: composer_fixture.jsonl.
// Many more: node composer_fixture.mjs /tmp/many.jsonl 3000 7 && COMPOSER_CASES=/tmp/many.jsonl cargo test -p editor --test composer
import fs from 'node:fs';
import path from 'node:path';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';

const T = process.env.EDITOR_TOOLS ?? '/tmp/ed', K = process.env.RW_HOME ?? '/tmp/rw/kit';
const esbuild = createRequire(T + '/')('esbuild');
const S = K + '/src/fluxer_app/src', P = K + '/src/packages', C = 'features/lexical/composer/', M = 'features/messaging/utils/';
const [out = path.join(import.meta.dirname, 'composer_fixture.jsonl'), texts = '12', seed = '1'] = process.argv.slice(2);

const files = [...['blockquoteLines', 'codeBlockIndent', 'codeBlockWrap', 'markdownSpans', 'slashSlotValidation', 'SlashSlotPersistence', 'specialMentions',
	'slashCommandOptions', 'guildNavigationMentions', 'composerTypeaheadTrigger', 'SlashSlotAutocompleteQuery'].map(f => C + f),
	...['SilentMessagePrefix', 'markdown/TypedEmojiMatch', 'AutocompleteTriggerPolicy', 'ReactionShorthandUtils', 'TextareaSegmentManager', 'SlashCommandUtils',
		'markdown/EmojiProviderSetup', 'markdown/parser/MarkdownParserWasm'].map(f => M + f)];
const real = f => files.includes(f) || /^(features\/messaging\/utils\/(markdown\/|RegexUtils)|features\/expressions\/utils\/(EmojiCodepointUtils|UnicodeEmojis|EmojiUtils)|lib\/list|media\/data|features\/lexical\/composer\/ComposerAutocompleteInsertion)/.test(f);
const find = f => [f, f + '.ts', f + '.tsx'].find(f => fs.existsSync(f) && fs.statSync(f).isFile());
const wasm = fs.readFileSync(K + '/src/fluxer_app/pkgs/markdown_parser/markdown_parser.wasm').toString('base64');
const plugin = {name: 'relay', setup(b) {
	b.onResolve({filter: /\.wasm$/}, () => ({path: 'wasm', namespace: 'stub'}));
	b.onResolve({filter: /^@app\//}, a => { const p = a.path.slice(5); return real(p) ? {path: find(S + '/' + p)} : {path: p, namespace: 'stub'}; });
	b.onResolve({filter: /^@fluxer\//}, a => ({path: find(P + '/' + a.path.slice(8))}));
	b.onResolve({filter: /^(@lingui|@phosphor-icons)\//}, a => ({path: a.path, namespace: 'stub'}));
	b.onLoad({filter: /.*/, namespace: 'stub'}, a => ({contents: a.path === 'wasm' ? `export default "data:application/wasm;base64,${wasm}";`
		: /^@lingui/.test(a.path) ? 'export const msg = m => m;' : a.path.endsWith('AppLogger') ? 'export class Logger { warn(...a) { throw a; } }' : a.path.endsWith('RuntimeConfig') ? "export default {getSnapshotOrNull: () => ({staticCdnEndpoint: 'https://cdn'})};" : a.path.endsWith('DesktopResourceUrl') ? 'export const resolveDesktopDisplayResourceURL = u => u;' : a.path.endsWith('types/Env') ? "export const MODE = 'production';" : 'module.exports = new Proxy({}, {get: (_, k) => k === "__esModule" || {}});', loader: 'js'}));
}};
const bundle = path.join(fs.mkdtempSync('/tmp/composer-'), 'composer.mjs');
await esbuild.build({stdin: {contents: files.map(f => `export * from '@app/${f}';`).join('\n'), resolveDir: T}, bundle: true, format: 'esm', platform: 'node', outfile: bundle,
	plugins: [plugin], nodePaths: [T + '/node_modules'], target: 'es2022', logLevel: 'warning', tsconfigRaw: {}});
const js = await import(pathToFileURL(bundle));
fs.rmSync(path.dirname(bundle), {recursive: true});
js.initializeEmojiParser();
await js.loadMarkdownParserWasm();

let state = Number(seed) >>> 0;
const random = () => { state = state + 0x6D2B79F5 >>> 0; let t = Math.imul(state ^ state >>> 15, state | 1); t = t + Math.imul(t ^ t >>> 7, t | 61) ^ t; return ((t ^ t >>> 14) >>> 0) / 2 ** 32; };
const int = n => Math.floor(random() * n), pick = list => list[int(list.length)], chance = p => random() < p;
const many = (n, f) => Array.from({length: n}, f);

const PIECES = ['**', '*', '_', '__', '~~', '||', '`', '``', '```', '```js\n', '```\n', '\n```', '\n', '\n', '\n', '\n\n', '\r\n', '\t', ' ', ' ', '  ', '    ', '> ', '> ', '\n> ', '\n> ', '>>> ', '\n>>> ', '>',
	'> [!NOTE]\n', '> > ', '# ', '\n## ', '-# ', '\n-# ', '- ', '\n1. ', '\\', '\\*', '\\\\', '\\:', '[a](https://b.dk)', '[a **b**](https://b.dk "t")', '[https://a.dk](https://b.dk)', 'https://b.dk/x_y', '<https://b.dk>',
	'<@1>', '<@&2>', '<#3>', '<:cat:4>', '<a:cat:5>', '<t:1700000000:R>', '<id:roles>', '</go on:6>', '@everyone', '@here', '@silent', '@silent ', '@bob', '#room', ':smile:', ':x', ':', ':a_b~1:', ':no-such:', '::skin-tone-2:', ':wave::skin-tone-2:',
	'+:', '+', '+:tada:', '\n| a | b |\n|---|:-:|\n| c | d |\n', '|', '😀', '👍🏽', '👨‍👩‍👧', '👁️‍🗨️', '❤️', '™', '🇩🇰', '🇩', '1️⃣', '#', 'a', 'ab', 'word', "don't", '3.14', 'x\'', 'é', 'e\u0301', 'क्ष', 'नि', 'ด้', '각', '\u1100\u1161\u11a8', '漢字', 'ひら', 'カナ',
	'\u200d', '\u200b', '\u00a0', '\u3000', '\ufeff', '\u2028', '\ufe0f', '\u202e', '\u{e0101}', 'ß', 'İ', '-', '.', ',', '"', '(', '/kick ', '/ban @bo', '/saved ', '/gif cat', '/klipy', '/sticker x', '/me', '/', 'true', '-12', '12', '1.5', 'www.b.dk', 'mailto:a@b.dk'];
const LONE = ['\ud83d', '\ude00'];
const line = () => many(1 + int(5), () => pick(PIECES)).join('');
const text = () => { const t = many(1 + int(chance(.2) ? 24 : 9), () => chance(.01) ? pick(LONE) : pick(PIECES)).join(''); return chance(.06) ? t.repeat(2) : t; };
const at = t => { const breaks = [...t.matchAll(/\n|`|> /g)].flatMap(m => [m.index, m.index + m[0].length]); return breaks.length && chance(.5) ? pick(breaks) : int(t.length + 1); };
const range = t => { const a = at(t), b = chance(.3) ? a : at(t); return [Math.min(a, b), Math.max(a, b)]; };
const FLAGS = js.DEFAULT_COMPOSER_MARKDOWN_FLAGS, flags = () => chance(.8) ? FLAGS : chance(.5) ? int(1 << 17) : -1 >>> 0;

// A text that is not whole UTF-16 travels as its units.
const pack = v => typeof v === 'string' ? (v.isWellFormed() ? v : {units: Array.from({length: v.length}, (_, i) => v.charCodeAt(i))}) : Array.isArray(v) ? v.map(pack)
	: v instanceof Set ? [...v].sort((a, b) => a - b) : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).filter(e => e[1] !== undefined).map(([k, v]) => [k, pack(v)])) : v ?? null;
const lines = [];
const write = (name, args, answer) => lines.push(JSON.stringify([name, pack(args), pack(answer)]));
const call = (name, ...args) => { const answer = js[name](...structuredClone(args)); write(name, args, answer); return answer; };

const quoteLines = t => { const {markerEnds} = js.findBlockquoteMarkers(t, js.computeMarkdownHighlightSpans(t)); let start = 0;
	return t.split('\n').flatMap((line, i) => { const l = {start, contentStart: start + markerEnds[i], end: start + line.length}; start += line.length + 1; return markerEnds[i] ? [l] : []; }); };
const segments = (t, n = int(4)) => { const cuts = many(n * 2, () => int(t.length + 1)).sort((a, b) => a - b);
	return many(n, (_, i) => segment(t, cuts[i * 2], cuts[i * 2 + 1])).filter(s => s.end > s.start); };
const segment = (t, start, end) => ({type: pick(['user', 'role', 'channel', 'navigation', 'emoji', 'special']), id: String(int(99)), displayText: t.slice(start, end), actualText: pick(['<@1>', '<:a:2>', '']), start, end});

function markdown() {
	const t = text(), f = flags(), analysis = js.analyzeComposerMarkdown(t, f), spans = analysis.spans;
	write('analyzeComposerMarkdown', [t, f], {spans: spans.map(s => [s.start, s.end, s.role, s.format]), codeBlocks: analysis.codeBlocks, links: analysis.links,
		tokens: analysis.tokens.map(k => [k.start, k.end, k.node.type]), textRanges: analysis.textRanges, escapes: analysis.escapes});
	write('markSilentMessagePrefix', [t], js.markSilentMessagePrefix(js.computeMarkdownHighlightSpans(t), t));
	write('splitSpansByLine', [t, t.split('\n')], js.splitSpansByLine(js.computeMarkdownHighlightSpans(t), t.split('\n')));
	const r = range(t);
	write('isCoveredByCode', [t, ...r], js.isCoveredByCode(js.computeMarkdownHighlightSpans(t), ...r));
	call('isInsideMarkdownCode', t, ...range(t), f);
	call('longestBacktickRun', t); call('closeOpenCodeFence', t);
	call('findCodeBlockBodies', t, f); call('isOffsetInsideCodeBlock', t, at(t));
	call('hasVisibleContent', chance(.5) ? t : many(int(4), () => pick([' ', '\n', '\u200b', '\u00ad', '\u{e0101}', '\ufe0f', '\u034f', '\u2800', 'a', '\ud800'])).join(''));
	call('analyzeCodeIndent', t, ...range(t), chance(.5));
	const code = '```js\n' + line() + '\n    ' + line() + '\n```'; call('analyzeCodeIndent', code, ...range(code), chance(.5));
	call('planCodeBlockWrap', t, ...range(t));
	const wrapped = line() + '\n' + line(), plan = js.planCodeBlockWrap(wrapped, 0, wrapped.length);
	if (plan) { const u = plan.opening.text + wrapped + plan.closing.text; call('planCodeBlockWrap', wrapped, 0, wrapped.length); call('planCodeBlockWrap', u, plan.selectionStart, plan.selectionEnd); }
	call('hasOpenCodeBefore', t, at(t)); call('findTypedSpecialMentions', t, chance(.3) ? null : at(t));
	const typed = js.readTypedEmojiSource(t, f);
	write('findTypedEmojiShortcodes', [t, f], js.findTypedEmojiShortcodes(typed)); { const from = at(t); write('findTypedEmojiShortcode', [t, f, from], js.findTypedEmojiShortcode(typed, from)); }
}

function quotes() {
	let t = text(); if (chance(.7)) t = many(1 + int(4), () => (chance(.7) ? pick(['> ', '> ', '> ', '>>> ', ' > ']) : '') + (chance(.4) ? '' : line())).join('\n');
	const f = flags(), l = quoteLines(t), most = chance(.5) ? undefined : t.length + int(5), caret = l.length && chance(.7) ? pick([l => l.start, l => l.contentStart, l => l.contentStart, l => l.end, l => l.end + 1])(pick(l)) : at(t);
	{ const m = js.findBlockquoteMarkers(t, js.computeMarkdownHighlightSpans(t, f), f, most); write('findBlockquoteMarkers', [t, f, most ?? null], m); }
	const m = js.findBlockquoteMarkers(t, js.computeMarkdownHighlightSpans(t)); write('findBlockquoteMarkers', [t, FLAGS, null], m);
	for (const name of ['planBlockquoteLineBreak', 'planBlockquoteBackspace', 'planBlockquoteForwardDelete']) call(name, t, l, Math.min(caret, t.length), f);
	const atoms = segments(t).map(({start, end}) => ({start, end})); if (l.length && chance(.1)) { const q = pick(l); if (q.contentStart < q.end) atoms.push({start: q.contentStart, end: q.end}); }
	const q = l.filter(q => q.contentStart < q.end), start = q.length ? pick(q).contentStart : caret;
	call('planBlockquoteContentStartDelete', t, l, atoms, start, pick(['character', 'character', 'word', 'word', 'line']));
	call('isInsideBlockquoteContent', l, caret);
	const p = chance(.5) ? text() : many(1 + int(4), () => pick(['', '> ', '>>> ', '```\n']) + line()).join(pick(['\n', '\r\n'])), [from, to] = range(t), a = chance(.7) ? Math.min(caret, t.length) : from;
	call('planBlockquotePaste', t, l, a, Math.max(a, to), {display: p, segments: segments(p)}, f);
	call('planBlockquoteDropCaret', from, to, at(t)); call('resolveBlockquoteSelection', l, caret, at(t)); call('resolveBlockquoteSelection', l, at(t), at(t));
	call('blockquoteContentRange', l, caret, at(t)); call('planBlockquoteMove', l, caret, chance(.5)); call('planBlockquoteLineDown', l, caret, t.length);
	call('dropTrailingEmptyBlockquoteLines', t + pick(['', '\n> ', '\n>  \t', '\n', ' \n\n> ']), f);
}

// One character or word after a quote mark, from everything that is hard to cut.
const HARD = [...'aé1.,\'’_-+*#! \t\n\u00a0', 'e\u0301', '\u0301', '\u0308', '\u200d', '\u200c', '\ufe0f', '\u20e3', '😀', '👍', '🏽', '🇩', '🇰', '👩', '❤', '©', '™', 'क', '\u094d', 'ष', '\u093f', 'ক', '\u09cd', 'ക', '\u0d4d', '\u0e01', '\u0e49', '\u0e33',
	'\u1100', '\u1161', '\u11a8', '\ua960', '\ud7b0', '\ud7cb', '가', '각', '漢', '々', 'ひ', 'カ', 'ー', '\uff76', '\u{20000}', '\u{1d165}', '\u{e0020}', '\u{e0101}', '\u0600', '\u{1f1e6}', 'Ⅷ', '²', '٣', '\u203f', '\u3099', ...LONE];
function cuts() {
	const before = '> ' + pick(['', '', pick(HARD), pick(HARD) + pick(HARD)]), t = before + many(1 + int(5), () => pick(HARD)).join('') + pick(['', ' a']), end = t.length;
	const caret = Math.min(before.length, end - 1);
	call('planBlockquoteContentStartDelete', t, [{start: 0, contentStart: caret, end: Math.max(caret + 1, end - int(2))}], [], caret, pick(['character', 'word']));
	const s = ':' + many(1 + int(3), () => pick(HARD)).join('') + ':'; write('findTypedEmojiShortcodes', [s, FLAGS], js.findTypedEmojiShortcodes(js.readTypedEmojiSource(s, FLAGS)));
}

const TYPES = ['string', 'user', 'channel', 'role', 'integer', 'number', 'boolean', 'choice'];
const ERRORS = ['required', 'unknown-user', 'unknown-role', 'unknown-channel', 'not-an-integer', 'not-a-number', 'not-a-boolean', 'invalid-choice'];
const VALUES = ['', ' ', '12', '-12', '1.5', '1.', '-1.25 ', '٣', 'true', ' TRUE', 'False', '<@1>', '<@!1>', '<@&2>', '<#3>', '<@1> ', '<:cat:4>', '<a:cat:5>', '😀', '@bob', 'bob', '@@bob', '#room', 'room', '@mods', 'mods', 'One', 'ONE', 'one', 'ΣΑΣ', 'σας', 'İ', 'two\u00a0', '@everyone', '<t:1>', '\ud83d'];
const choices = () => pick([[], [{name: 'One', value: '1'}, {name: 'σας', value: 'two'}, {name: 'i̇', value: 'three'}], [{name: 'One', value: 'One'}]]);
const option = () => ({name: pick(['user', 'reason', 'a-b_1', 'Bad', '', 'x'.repeat(32), 'x'.repeat(33)]), description: pick(['', 'Hvor? "ja" æ😀 \\ \u2028\u0001', 'two\nlines']), type: pick(TYPES), required: chance(.1),
	...chance(.5) && {allowEmpty: chance(.5)}, ...chance(.6) && {choices: choices()}});
const good = () => { const o = option(); return {...o, name: 'o' + int(9), description: pick(['', 'Hvor? "ja" æ😀 \\ \u2028\u0001']), required: false, ...o.type === 'choice' && {choices: [{name: 'One', value: '1'}]}}; };
const slot = () => { const version = 1 + int(2), touched = chance(.7), validity = touched ? pick(['neutral', 'valid', 'invalid']) : 'neutral';
	return {version, optionName: pick(['user', 'a-b_1']), optionType: pick(TYPES), required: chance(.5), description: pick(['', 'Hvor? "ja" æ😀 \\\u0007 \'%()']), choices: choices(), validity,
		validationError: validity === 'invalid' || validity === 'neutral' && chance(.2) ? pick(ERRORS) : null, touched, ...version === 2 && {allowEmpty: chance(.5)}}; };
function spoil(value) {
	const v = structuredClone(value), keys = Object.keys(v), key = pick(keys);
	switch (int(6)) {
		case 0: delete v[key]; break;
		case 1: v.extra = 1; break;
		case 2: v[key] = pick([null, 1, 'x', true, [], {}, 3, 'valid', 'required', 'Bad!', '/go', [1], [{name: 'a', value: ''}], [{name: 'a', value: 'b', c: 1}], many(26, () => ({name: 'a', value: 'b'})), [{name: 'a\n', value: 'b'}]]); break;
		case 3: v.version = pick([1, 2, 3, '1', null]); break;
		default:
	}
	return v;
}
const damage = id => chance(.8) ? id : pick([id + '%', id + '%C3', id.replace('%7B', '{'), id + 'æ', id.slice(0, -1), id.toUpperCase(), 'x' + id, id.replace('version%22%3A1', 'version%22%3A1.0'), id + '%20', id + 'x'.repeat(33000)]);
function slash() {
	const type = pick(TYPES), raw = pick(VALUES), known = {bob: '7', mods: '8', room: '9'}, has = chance(.8), list = chance(.8) ? choices() : undefined, required = pick([undefined, true, false]);
	const resolve = q => q in known ? {id: known[q]} : null;
	write('validateSlot', [type, raw, has, required ?? false, list ?? null], js.validateSlot(type, raw, {required, choices: list, ...has && {resolveUser: resolve, resolveRole: resolve, resolveChannel: resolve}}));
	call('parseComposerWireToken', chance(.7) ? pick(VALUES) : text()); call('parseComposerWireId', pick(VALUES), pick(['user', 'role', 'channel']));
	call('normalizeSlotAutocompleteQuery', {commandName: null, optionName: 'x', optionType: type, choices: [], query: pick(VALUES)});
	const options = many(int(4), chance(.7) ? good : option), {required: must, optional} = js.partitionSlashCommandOptions(options);
	write('partitionSlashCommandOptions', [options], [must, optional]); call('computeAbsentOptionalOptions', options, ['user', 'o1', 'o2', 'o3']);
	const command = pick(['/go', '/go', '/go-on_2', 'go', '/Go', '/' + 'x'.repeat(33)]), id = call('createSlashCommandStateSegmentId', command, options);
	call('parsePersistedSlashCommandOptions', chance(.5) ? options : options.map(spoil));
	const commandId = 'slash-command-state:' + encodeURIComponent(JSON.stringify(spoil({version: 1, commandName: command, optionalOptions: options})));
	call('parseSlashCommandStateSegment', {type: chance(.9) ? 'special' : 'user', id: damage(id ?? commandId), displayText: command, actualText: chance(.9) ? command : '/go', start: 0, end: 3});
	call('parseSlashCommandStateSegment', {type: 'special', id: commandId, displayText: command, actualText: command, start: 0, end: 3});
	const s = slot(), slotId = damage(call('createSlashSlotStateSegmentId', s)), spoiled = 'slash-slot-state:' + encodeURIComponent(JSON.stringify(spoil(s)));
	call('parseSlashSlotStateSegmentId', slotId); call('parseSlashSlotStateSegmentId', spoiled); call('isSlashSlotStateSegmentId', spoiled);
	const display = pick(VALUES), v = js.validateSlot(s.optionType, display, {choices: s.choices});
	call('parseSlashSlotStateSegment', {type: 'special', id: slotId, displayText: pick([' ', ' ', ' ', '']) + display, actualText: pick([' ', ' ', ' ', 'x']) + (chance(.7) ? v.resolvedWire ?? display : pick(VALUES)), start: 0, end: 9});
}

function small() {
	const t = chance(.5) ? text() : pick(['', ' ', '\n ', 'a ', '\u3000']) + pick(PIECES) + pick(PIECES) + pick(['', '', ' ', 'x']);
	for (const s of [t, pick(['+:a:', '+:', '+:smi', ' +:a_b::skin-tone-3:', '+:a::skin-tone-6:', '+::', '/kick @b', '/ban  x', '/msg ', '/gif', '/klipy a\nb', '/saved  @x', '/stickerx', ':ab', ' :a', ':ſk', '@', 'a@b', '#', '/a b', '/saved a\u2028']) + pick(['', '', ' ', ':', 'a'])]) {
		call('buildComposerMenuMatch', s, s.slice(int(s.length + 1))); write('detectAutocompleteTrigger', [s], (r => r && {type: r.type, index: r.match.index, match: [...r.match], matchedText: r.matchedText})(js.detectAutocompleteTrigger(s)));
		call('isEmojiReactionShorthand', s); call('isReactionShorthandText', s); call('isReactionShorthandPrefix', s, pick(['', ' ', '\n', 'a'])); call('parseSilentMessagePrefix', pick(['', ' ', '\n\u00a0']) + pick(['@silent', '@Silent', '']) + s);
	}
	call('isAutocompleteTriggerAllowed', pick(['mention', 'gif']), pick([undefined, [], ['mention', 'emoji']]));
	{ const channel = pick([null, {guildId: '1', dm: false}, {guildId: null, dm: true}, {guildId: null, dm: false}]), special = pick([undefined, true, false]), triggers = pick([undefined, ['mention'], ['gif']]), can = chance(.5);
		write('areSpecialMentionsAllowed', [channel && {inGuild: channel.guildId != null, isGroupDm: channel.dm}, special ?? null, triggers ?? null, can], js.areSpecialMentionsAllowed(channel && {guildId: channel.guildId, isGroupDM: () => channel.dm}, special, triggers, can)); }
	const d = text(), list = segments(d, int(5)), m = new js.TextareaSegmentManager(); if (chance(.3)) list.reverse(); m.setSegments(structuredClone(list));
	const [from, to] = range(d), length = int(6), actual = m.displayToActual(d), updated = structuredClone(m.updateSegmentsForTextChange(from, to, length)), {newText, newSegments} = m.insertSegment(d, from, '@bob', '<@1>', 'user', '1');
	write('TextareaSegmentManager', [d, list, from, to, length], [actual, updated, newText, newSegments]);
}

for (const kind of ['user', '@here', '@everyone']) call('isSpecialMentionKind', kind);
call('createSpecialMentionPayload', '@here'); call('createRolesNavigationPayload', 'Roles');
for (let i = 0; i < Number(texts); i += 1) { markdown(); quotes(); cuts(); cuts(); cuts(); slash(); small(); }
const short = process.argv[2] ? lines : lines.filter(l => l.length < 1500);
fs.writeFileSync(out, short.join('\n') + '\n');
console.log(short.length + ' calls, ' + fs.statSync(out).size + ' bytes');
