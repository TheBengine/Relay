// The addresses of GIFs, saved media and attachments, read by the Rust window and by the source in Chromium:
//   scripts/build.sh tests-keys && node tests-keys/addresses.mjs [cases] [seed]
import fs from 'node:fs'; import path from 'node:path'; import {createRequire} from 'node:module'; import {fileURLToPath} from 'node:url';
const here = path.dirname(fileURLToPath(import.meta.url)), home = process.env.RW_HOME ?? '/tmp/rw/kit', app = home + '/src/fluxer_app/src', packages = home + '/src/packages';
const {chromium} = createRequire(process.env.NODE_PATH ? process.env.NODE_PATH + '/' : import.meta.url)('playwright'), {build} = createRequire(home + '/oracle/package.json')('esbuild');
const cases = +(process.argv[2] ?? 20000); let seed = +(process.argv[3] ?? 7);
const around = {
	'@lingui/core/macro': `export const msg = d => d;`,
	'@app/features/app/state/RuntimeConfig': `const snapshot = {apiEndpoint: 'https://relay.test/api', mediaEndpoint: 'https://relay.test/media', features: {proxy_attachments_through_api: true}}; export default {getSnapshotOrNull: () => snapshot};`,
};
fs.mkdirSync('target/oracle', {recursive: true});
await build({entryPoints: [here + '/addresses.ts'], outfile: 'target/oracle/addresses.js', bundle: true, format: 'esm', target: 'es2022', logLevel: 'error', plugins: [{name: 'source', setup(b) {
	b.onResolve({filter: /^@/}, ({path: name}) => around[name] ? {path: name, namespace: 'around'} : {path: (name.startsWith('@fluxer/') ? packages + name.slice(7) : app + name.slice(4)) + '.ts'});
	b.onLoad({filter: /.*/, namespace: 'around'}, ({path: name}) => ({contents: around[name], loader: 'js'}));
}}]});
const browser = await chromium.launch(), page = await browser.newPage();
await page.route('**/*', r => { const at = new URL(r.request().url()).pathname, file = at === '/original.js' ? 'target/oracle/addresses.js' : 'dist/tests-keys' + at; return /js$|wasm$/.test(at) ? r.fulfill({contentType: at.endsWith('wasm') ? 'application/wasm' : 'text/javascript', body: fs.readFileSync(file)}) : r.fulfill({contentType: 'text/html', body: '<!doctype html>'}); });
await page.goto('http://127.0.0.1/');

const rnd = n => (seed = seed * 48271 % 2147483647) % n, one = all => all[rnd(all.length)];
const word = () => one(['good-cat', 'Good_Cat', 'cat.gif', 'a.tar.gz', '%20', 'caf%C3%A9', '%zz', '', 'x', 'cat-gif-12', 'cat-gifv-3-gif-9', 'æ ø', '12345', '99', 'view', 'gif', '.png', 'a%2Fb', "it's(1)"]);
const start = () => one(['https://klipy.com/', 'https://www.KLIPY.com/', 'http://klipy.com/', 'https://tenor.com/', 'https://www.tenor.com/', 'https://relay.test/api/', 'https://relay.test/api/v1/', 'https://relay.test/media/', 'https://relay.test/', 'https://me@relay.test/api/', 'https://a.b.com/', 'https://a.com/', '/', '', ' https://klipy.com/', 'HTTPS://tenor.com/', 'fluxer-app://app/']);
const middle = () => one(['gif/', 'gifs/', 'Clips/', 'clip/', 'view/', 'VIEW/', 'en/view/', 'pt-BR/view/', 'eng/view/', 'channels/5/attachments/6/', 'channels/5/attachments/', 'attachments/5/6/', 'attachments/5/', '', 'x/']);
const field = () => one(['ex=65a0b1c2', 'is=65a0b1c2', 'hm=' + 'ab'.repeat(32), 'uc=dp', 'ex=0', 'mt=token', 'mid=7', 'mid=8&mid=9', 'w=100', '%65x=1', 'a+b=c', '', '=', 'mt']);
const signed = 'ex=7fffffff&is=65a0b1c2&hm=' + 'ab'.repeat(32);
const urls = Array.from({length: cases}, () => start() + middle() + word() + one(['', '', '/', '/' + word(), '//']) + one(['', '?', '?' + field(), '?' + [field(), field(), field()].join('&'), '?' + signed]) + one(['', '', '', '#', '#x?ex=1']));
const served = JSON.stringify({"codename":"tungsten","api_code_version":1,"version":"relay","endpoints":{"api":"https://relay.test/api","api_client":"https://relay.test/api","api_public":"https://relay.test/api","gateway":"wss://relay.test/gateway","media":"https://relay.test/media","static_cdn":"https://relay.test/static","marketing":"https://relay.test","admin":"https://relay.test/admin","invite":"https://relay.test/invite","gift":"https://relay.test/gift","webapp":"https://relay.test"},"features":{"proxy_attachments_through_api":true,"voice_enabled":true,"stripe_enabled":false,"self_hosted":true,"presigned_attachment_uploads":true,"emails_enabled":false,"account_identity":"username","tag_style":"none","discovery_enabled":false,"interaction_tier":"unheard of"},"gif":{"provider":"giphy","display_name":"GIPHY","attribution_required":true},"registration":{"mode":"closed","admin_registration_urls_enabled":false},"community":{"single_community":false,"single_community_guild_id":null,"direct_messages_disabled":true,"guild_create_access":true},"services":{"gif_enabled":true,"youtube_enabled":false,"bluesky_enabled":false,"connection_providers":[]},"limits":{"version":2,"traitDefinitions":[],"rules":[{"id":"relay","overrides":{"max_guild_emojis":250,"unknown":1}}],"defaultsHash":"relay"},"push":{"public_vapid_key":null},"app_public":{"branding":{"product_name":"Relay","icon_url":null,"theme_color":"#000","premium_page_color":"ABC"},"setup":{"configured":true,"admin_url":null},"legal":{"terms_url":null,"privacy_url":null},"registration":{"collect_date_of_birth":false}}});
const [mine, theirs] = await page.evaluate(async ([urls, served]) => { const rust = await import('/tests_keys.js'), source = await import('/original.js'); await rust.default(); const wrong = rust.serve(served); if (wrong) throw new Error(wrong); return [rust, source].map(t => urls.map(url => t.address(url))); }, [urls, served]);
const read = [0, 2, 10].map(k => theirs.filter(t => JSON.parse(t)[k]).length);
let failed = 0; const said = new Set(); urls.forEach((url, i) => { if (mine[i] === theirs[i]) return; failed++; const [a, b] = [mine[i], theirs[i]].map(JSON.parse), at = a.findIndex((v, k) => JSON.stringify(v) !== JSON.stringify(b[k])); if (said.size < 12 && !said.has(at)) { said.add(at); console.log(`FAIL ${url}\n     #${at} rust ${JSON.stringify(a[at])}\n     source ${JSON.stringify(b[at])}`); } });
console.log(`${urls.length - failed} of ${urls.length} addresses read the same (${read[0]} of Klipy, ${read[1]} of Tenor, ${read[2]} attachments)`); await browser.close(); process.exit(failed ? 1 : 0);
