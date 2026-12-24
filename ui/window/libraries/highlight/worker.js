// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/code_highlighting/workers/ArboriumHighlightWorker.ts
//
// Joins the parts of the library in a worker; everything around it is in
// crates/markdown/src/highlight. `grammars.json` says which file of the present window is a language's.
import * as arborium from './arborium.js';

const MAX_SOURCE = 50000, MAX_OUTPUT = 200000, MAX_WASM = 32 * 1024 * 1024;
const languages = fetch(new URL('grammars.json', import.meta.url)).then((answer) => answer.json());

async function wasm(name) {
	const answer = await fetch(new URL('/assets/' + (await languages)[name], import.meta.url), {credentials: 'omit', redirect: 'error', referrerPolicy: 'no-referrer', signal: AbortSignal.timeout(30000)});
	if (!answer.ok) throw new Error(`${name}.wasm returned ${answer.status}`);
	if (Number(answer.headers.get('content-length')) > MAX_WASM) throw new Error(`${name}.wasm exceeded its size limit`);
	return answer;
}
arborium.setConfig({
	resolveHostJs: () => import('./arborium_host.js'),
	resolveHostWasm: () => wasm('host'),
	resolveJs: async ({language}) => {
		if (!Object.hasOwn(await languages, language)) throw new Error(`No bundled arborium grammar for language '${language}'`);
		return import('./grammar.js?' + language);
	},
	resolveWasm: ({language}) => wasm(language),
	logger: console,
});

async function highlight({id, language, source}) {
	const progress = (phase) => postMessage({id, status: 'progress', phase});
	if (source.length >= MAX_SOURCE) return {id, status: 'skipped', reason: 'source_limit'};
	progress('initializing');
	const detected = language === 'auto' ? arborium.detectLanguage(source) : language;
	const name = detected ? arborium.normalizeLanguage(detected) : null;
	if (!name || !arborium.availableLanguages.includes(name)) return {id, status: 'skipped', reason: 'language'};
	progress('loading');
	if (!(await arborium.loadGrammar(name))) return {id, status: 'skipped', reason: 'language'};
	await arborium.highlight(name, '');
	progress('highlighting');
	const html = await arborium.highlight(name, source);
	return html.length > MAX_OUTPUT ? {id, status: 'skipped', reason: 'output_limit'} : {id, status: 'success', html};
}
// One at a time: the window sends the next when this one is answered.
onmessage = ({data}) => highlight(data).then(postMessage, (error) => postMessage({id: data.id, status: 'error', message: String(error?.message ?? error).slice(0, 4096)}));
