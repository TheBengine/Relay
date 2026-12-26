// Drives the page inside the app (see try.sh): try.mjs APP SERVER OUT
import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { _android as android } from 'playwright';

const [app, server, out] = process.argv.slice(2);
const adb = (...words) => execFileSync('adb', words, { maxBuffer: 1 << 26 });
let count = 0;
const picture = (name) => {
  writeFileSync(`${out}/${String(++count).padStart(2, '0')}-${name}.png`, adb('exec-out', 'screencap', '-p'));
  console.log('picture', name);
};
const pause = (ms) => new Promise((done) => setTimeout(done, ms));

let [device] = await android.devices();
const page = await (await device.webView({ pkg: app }, { timeout: 90_000 })).page();
page.setDefaultTimeout(45_000);
const faults = [];
page.on('pageerror', (error) => faults.push(String(error)));
const press = (text) => page.getByText(text, { exact: true }).last().click();

try {
  await page.getByText('Continue as guest').last().waitFor();
  picture('start');
  await page.getByText('Continue as guest').last().click();
  await press('Saved servers and other options');
  await press('Sign in to a server');
  const field = page.locator('[role=dialog] input:not([type=password])').last();
  await field.fill(server);
  await press('Continue');
  await page.locator('input[type=password]').last().fill('Only-For-This-Test-2026!');
  await field.fill('Alex');
  picture('sign-in');
  await press('Sign in');
  await page.locator('[aria-label*="The Commons"]').first().click();
  await pause(1500);
  picture('community');
  await press('general');
  await page.getByText('Hello from the server side.').last().waitFor();
  picture('channel');
  const accept = page.getByText('Accept and continue').last();
  if (await accept.isVisible()) await accept.click();
  await page.locator('[role=textbox], textarea').last().click();
  await page.keyboard.type('Hello from a phone');
  await pause(1500);
  picture('keyboard');
  await page.keyboard.press('Enter');
  await pause(500);
  const send = page.getByRole('button', { name: /send/i }).last();
  if (await send.isVisible()) await send.click();
  await pause(3000);
  picture('sent');

  // A finger held on a message opens what can be done with it, and lifting it
  // chooses nothing. The back button closes that, then goes to the channels.
  // The page begins under the status bar, 24 points high on this phone.
  const at = await page.locator('[data-message-id]').last().evaluate((message) => {
    const place = message.getBoundingClientRect();
    return { x: 150 * devicePixelRatio, y: (place.bottom - 12 + 24) * devicePixelRatio };
  });
  const point = [at.x, at.y].map((value) => String(Math.round(value)));
  adb('shell', 'input', 'swipe', ...point, ...point, '900');
  await pause(1000);
  picture('held');
  const copy = page.getByText('Copy message', { exact: true }).last();
  await copy.waitFor();
  const back = async () => {
    adb('shell', 'input', 'keyevent', 'KEYCODE_BACK');
    await pause(1500);
  };
  await back();
  if (await copy.isVisible()) throw new Error('the back button did not close the sheet');
  await back();
  picture('back');
  const place = new URL(page.url()).pathname.split('/').filter(Boolean);
  if (place.length !== 2) throw new Error(`the back button led to ${place.join('/')}`);
  await page.getByText('You', { exact: true }).last().click();
  await page.getByRole('button', { name: /settings/i }).first().click();
  await pause(1500);
  picture('settings');
  await back();
  await back();

  // The same after Android ended the app: still signed in.
  // A new connection, or Playwright hands out the page of the ended app.
  await device.close();
  adb('shell', 'am', 'force-stop', app);
  adb('shell', 'am', 'start', '-W', '-n', `${app}/io.github.thebengine.relay.MainActivity`);
  await pause(3000);
  [device] = await android.devices();
  const again = await (await device.webView({ pkg: app }, { timeout: 90_000 })).page();
  // Relay opens where the person was: in the channel, or at the list of communities.
  const inside = again.getByText('Hello from a phone').or(again.locator('[aria-label*="The Commons"]'));
  try {
    await inside.locator('visible=true').first().waitFor({ timeout: 60_000 });
  } catch (error) {
    console.log('the page after the restart:', again.url(), (await again.locator('body').innerText()).slice(0, 1500));
    throw error;
  } finally {
    picture('again');
  }
  if (!(await again.getByText('Hello from a phone').last().isVisible())) {
    await again.locator('[aria-label*="The Commons"]').first().click();
    await again.getByText('general', { exact: true }).last().click();
    await again.getByText('Hello from a phone').last().waitFor();
  }
  await pause(1500);
  picture('channel-again');
  if (await again.locator('[data-flx^="channel.divider.unread-line"], [data-flx^="channel.divider.unread-badge"]').count()) throw new Error('a message of their own is marked as new');
} finally {
  if (faults.length) console.log('faults of the page:\n' + faults.join('\n'));
  await device.close();
}
