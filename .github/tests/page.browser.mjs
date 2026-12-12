// Drives the real page in Chromium. Needs Playwright, so the pull request check
// does not run it. Run it by hand with: node --test .github/tests/page.browser.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { extname, join, normalize } from 'node:path';

const { chromium } = createRequire(import.meta.url)('playwright');
const root = fileURLToPath(new URL('../../', import.meta.url));
const types = { '.html': 'text/html', '.mjs': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml' };
const ID = '4be44aef-8c98-4db6-a9d5-81c2eb311330';
const CHANNEL = '89e0480e-572b-4a5f-ad81-a097a312b512';
const FRAGMENT = `v=6&server=https%3A%2F%2Fchat.example.org&server_id=${ID}&ch=${CHANNEL}&invite=synthetic-code`;
const NATIVE = `relay://join?v=6&server=https%3A%2F%2Fchat.example.org&server_id=${ID}&ch=${CHANNEL}#invite=synthetic-code`;
const WEB = `https://thebengine.github.io/Relay/#${FRAGMENT}`;

const server = createServer(async (request, response) => {
  const path = normalize(new URL(request.url, 'http://localhost').pathname).replace(/^[/\\]+/, '') || 'index.html';
  try {
    const body = await readFile(join(root, path));
    response.writeHead(200, { 'content-type': types[extname(path)] ?? 'application/octet-stream' }).end(body);
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise(done => server.listen(0, '127.0.0.1', done));
const origin = `http://127.0.0.1:${server.address().port}`;
const browser = await chromium.launch();
test.after(async () => { await browser.close(); server.close(); });

async function open(hash, { clipboardFails = false } = {}) {
  const context = await browser.newContext();
  await context.grantPermissions(['clipboard-read', 'clipboard-write'], { origin });
  // The download must never leave this machine during a test.
  await context.route('https://github.com/**', route => route.fulfill({ status: 204 }));
  const page = await context.newPage();
  page.setDefaultTimeout(3000);
  if (clipboardFails) {
    await page.addInitScript(() => { navigator.clipboard.writeText = () => Promise.reject(new Error('blocked')); });
  }
  await page.goto(`${origin}/${hash}`);
  if (!clipboardFails) await page.evaluate(() => navigator.clipboard.writeText('what the visitor had copied before'));
  return page;
}
const clipboard = page => page.evaluate(() => navigator.clipboard.readText());

test('a version 6 invitation opens and offers the app link with its channel', async () => {
  const page = await open(`#${FRAGMENT}`);
  assert.equal(await page.textContent('#heading'), 'Your friends are waiting.');
  assert.equal(await page.getAttribute('#open-relay', 'href'), NATIVE);
});

test('downloading from an invitation copies that invitation for the first start of Relay', async () => {
  const page = await open(`#${FRAGMENT}`);
  await page.click('#download-invited');
  await page.waitForFunction(() => document.getElementById('download-status').textContent !== '');
  assert.equal(await clipboard(page), WEB);
  assert.match(await page.textContent('#download-status'), /^Invitation copied/);
});

test('when the browser refuses to copy, the page says how to go on', async () => {
  const page = await open(`#${FRAGMENT}`, { clipboardFails: true });
  await page.click('#download-invited');
  await page.waitForFunction(() => document.getElementById('download-status').textContent !== '');
  assert.match(await page.textContent('#download-status'), /return to this page/i);
  assert.match(await page.textContent('#download-status'), /could not be copied/);
});

test('downloading without an invitation leaves the clipboard alone', async () => {
  const page = await open('');
  await page.click('#empty-state a.primary');
  await page.waitForTimeout(300);
  assert.equal(await clipboard(page), 'what the visitor had copied before');
});

test('an older invitation still opens as before', async () => {
  const page = await open(`#v=1&server=https%3A%2F%2Fchat.example.org&server_id=${ID}&invite=synthetic-code`);
  assert.equal(
    await page.getAttribute('#open-relay', 'href'),
    `relay://join?v=1&server=https%3A%2F%2Fchat.example.org&server_id=${ID}#invite=synthetic-code`,
  );
});
