// SPDX-License-Identifier: AGPL-3.0-or-later
// Takes the tracking out of addresses made from every rule, with the source and with `state`, and compares.
// scripts/build.sh tests-state --out dist/tests-state && node --experimental-strip-types tests-state/sanitize.mjs <fluxer_app/src>
import {readFileSync} from 'node:fs';
import {createServer} from 'node:http';
import {createRequire, registerHooks} from 'node:module';
import {pathToFileURL} from 'node:url';
import {inside} from '../scripts/inside.mjs';

const source = process.argv[2];
registerHooks({
	resolve: (name, context, next) =>
		name.startsWith('@app/') ? {url: `${pathToFileURL(`${source}/${name.slice(5)}`)}.ts`, shortCircuit: true} : next(name, context),
});
const at = (name) => pathToFileURL(`${source}/features/messaging/utils/${name}.ts`);
const {TRACKING_URL_RULES} = await import(at('TrackingUrlRules'));
const {sanitizeTrackingURL} = await import(at('TrackingUrlSanitizer'));

const inner = 'https://example.org/a_b?x=1&utm_source=me#part';
const addresses = [
	'nonsense', 'ftp://example.org/?utm_source=a', 'https://example.org', 'https://example.org/?utm_source=a#', 'http://EXAMPLE.org/ø?utm_id=1&b=c d&e=%zz',
	'https://youtu.be/abc?si=1&t=2', 'https://www.youtube.com/watch?v=1&pp=2&is=3', 'https://notyoutube.com/?si=1', 'https://example.org/?a=&b=1&c=',
	`https://click.redditmail.com/CL0/${encodeURIComponent(inner)}/1/x`, `https://go.redirectingat.com/?id=1&url=${encodeURIComponent(inner)}`,
	'https://www.google.com/amp/s/example.org/story?amp', 'https://cdn.ampproject.org/v/s/example.org/a#aoh=1',
	`https://urldefense.proofpoint.com/v2/url?u=https-3A__example.org_a&d=1`,
];
for (const rule of TRACKING_URL_RULES) {
	const pattern = rule.match.source.replace(/\\\//g, '/').replace(/\\\./g, '.').replace(/[\\^$()?*+|]/g, '');
	const hosts = rule.hosts ?? [/^[a-z0-9.-]+\.[a-z]+$/.test(pattern) ? pattern : 'example.com'];
	const {param = 'q', encoding = 'base64', jsonKey, targetPath, handler} = rule.decode ?? {};
	const plain = handler === 'patchbot.io' ? `a|b|${encodeURIComponent(inner)}` : handler === 'twitch.tv-email' ? '{"name":"twitch_favorite_up","channel":"me"}' : jsonKey ? JSON.stringify({[jsonKey]: inner}) : inner;
	const encoded = {base64: btoa(plain), hex: Buffer.from(plain).toString('hex')}[encoding] ?? encodeURIComponent(plain);
	const params = [...(rule.removeParams ?? []), ...(rule.allowParams ?? [])].map((name) => `${encodeURIComponent(name)}=1`);
	for (const host of hosts) {
		for (const path of ['/', '/amp/', '/a/ref=x/pd_rd_r/b', targetPath ? `/x/${encoded}` : '/news/amp/story']) {
			const redirect = rule.redirectParam ? `&${rule.redirectParam.toUpperCase()}=${encodeURIComponent(inner)}` : '';
			for (const query of ['', `?keep=1&${params.join('&')}`, `?utm_source=a${redirect}`, `?${param}=${encodeURIComponent(encoded)}#h`, `?${params[0] ?? 'a='}&z=`]) {
				addresses.push(`https://${host}${path}${query}`, `http://sub.${host}${path}${query}`);
			}
		}
	}
}

const types = {html: 'text/html', js: 'text/javascript', wasm: 'application/wasm'};
const server = createServer((request, answer) => {
	const name = request.url === '/' ? 'index.html' : request.url.slice(1);
	try {
		const body = name === 'index.html' ? '<!doctype html>' : readFileSync(inside('dist/tests-state', name));
		answer.writeHead(200, {'content-type': types[name.split('.').pop()] ?? 'text/plain'}).end(body);
	} catch {
		answer.writeHead(404).end();
	}
}).listen(0, '127.0.0.1');
const address = `http://127.0.0.1:${server.address().port}/`;
const browser = await createRequire(import.meta.url)('playwright').chromium.launch();
const page = await browser.newPage();
await page.goto(address);
const ours = await page.evaluate(async (addresses) => {
	const window = await import('/app.js'.replace('app', 'tests_state'));
	await window.default();
	return addresses.map((one) => window.sanitize(one));
}, addresses);
await browser.close();
server.close();
let [wrong, changed] = [0, 0];
addresses.forEach((one, index) => {
	const theirs = sanitizeTrackingURL(one);
	changed += theirs !== one;
	if (theirs === ours[index]) return;
	if (wrong++ < 15) console.log(`${one}\n  source ${theirs}\n  ours   ${ours[index]}`);
});
console.log(`${addresses.length} addresses, ${changed} changed by the source, ${wrong} different`);
process.exit(wrong ? 1 : 0);
