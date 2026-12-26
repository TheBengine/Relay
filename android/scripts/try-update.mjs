// Somebody signs in with a Relay account through the phone's browser, and Relay
// updates itself (see try.sh): try-update.mjs APP OUT CONTROL_PORT
import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { _android as android } from 'playwright';

const [app, out, control] = process.argv.slice(2);
const adb = (...words) => execFileSync('adb', words, { maxBuffer: 1 << 26 });
const shell = (words) => adb('shell', words).toString().replaceAll('\r', '');
let count = 60;
const picture = (name) => {
  writeFileSync(`${out}/${++count}-${name}.png`, adb('exec-out', 'screencap', '-p'));
  console.log('picture', name);
};
const pause = (ms) => new Promise((done) => setTimeout(done, ms));
const until = async (what, look, seconds = 60) => {
  const began = Date.now();
  while (Date.now() - began < seconds * 1000) {
    const found = await look();
    if (found) {
      console.log(`ok    ${what} (${((Date.now() - began) / 1000).toFixed(1)} s)`);
      return found;
    }
    await pause(500);
  }
  picture('stopped');
  console.log(shell('dumpsys activity activities | grep -E "ResumedActivity|topResumed"'));
  throw new Error(`waited for ${what}`);
};
const inFront = () => /topResumedActivity=\S+ \S+ ([\w.]+)\//.exec(shell('dumpsys activity activities'))?.[1];
const version = () => Number(/versionCode=(\d+)/.exec(shell(`dumpsys package ${app}`))[1]);
const start = () => shell(`am start -W -n ${app}/io.github.thebengine.relay.MainActivity`);
const open = async () => {
  const [device] = await android.devices();
  const page = await (await device.webView({ pkg: app }, { timeout: 90_000 })).page();
  page.setDefaultTimeout(45_000);
  return [device, page];
};
/** Presses something of Android's own that says one of these words. */
const press = (...words) => {
  shell('uiautomator dump /sdcard/screen.xml');
  const screen = shell('cat /sdcard/screen.xml');
  for (const [, text, x1, y1, x2, y2] of screen.matchAll(/ text="([^"]*)"[^>]*? bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"/g)) {
    if (!words.includes(text)) continue;
    shell(`input tap ${(+x1 + +x2) >> 1} ${(+y1 + +y2) >> 1}`);
    return text;
  }
};

let [device, page] = await open();
await page.getByText('Sign in to Relay', { exact: true }).last().click();
let read = 0;
const opened = async () => {
  const pages = shell(`run-as ${app} sh -c 'cat files/opened 2>/dev/null; true'`).split('\n').filter(Boolean);
  return pages.length > read && pages[read++];
};
// Relay's own sign-in, then the Friends service's.
for (const which of ['the sign-in page', "the Friends service's page"]) {
  const address = await until(which, opened);
  await until('the browser over Relay', () => inFront() !== app, 20);
  picture('browser');
  // As long as a password takes to type: Relay must still be there to answer.
  await pause(read === 1 ? 75_000 : 2000);
  const answer = await fetch(`http://127.0.0.1:${control}/visit?${new URLSearchParams({ name: 'noor', page: address })}`);
  if (!answer.ok) throw new Error('Relay did not take the answer of the browser');
}
await until('Relay in front again', () => inFront() === app, 20);
await until('Relay open and signed in', () => new URL(page.url()).pathname.startsWith('/channels'), 60);
await pause(2000);
picture('signed-in');

// The first look is half a minute after the start.
const before = version();
const offer = page.getByRole('button', { name: 'Download update', exact: true });
await offer.waitFor({ timeout: 90_000 });
picture('update-offered');
await offer.click();
const install = page.getByRole('button', { name: 'Install update', exact: true });
await install.waitFor({ timeout: 240_000 });
picture('update-ready');
// Android first asks whether Relay may install at all.
await install.click();
await until("Android's question", () => inFront() !== app, 20);
picture('may-relay-install');
shell(`appops set ${app} REQUEST_INSTALL_PACKAGES allow`);
shell('input keyevent KEYCODE_BACK');
await until('Relay in front again', () => inFront() === app, 20);
await install.click();
await until('the new version', () => {
  if (version() === before + 1) return true;
  const pressed = press('Update', 'Install');
  if (pressed) console.log(`Android asked, pressed ${pressed}`);
  return false;
}, 180);
await device.close().catch(() => {});
await until('the word that Relay was updated', () => shell('dumpsys notification --noredact').includes('Relay was updated'), 60);
picture('updated');
start();
await pause(3000);
[device, page] = await open();
await until('still signed in', () => new URL(page.url()).pathname.startsWith('/channels'), 60);
await pause(3000);
if (await page.getByText('Sign in to Relay', { exact: true }).count()) throw new Error('the update signed the person out');
picture('after-update');
await device.close();
