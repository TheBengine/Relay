// A call on the phone (see try.sh): try-call.mjs APP SERVER OUT PEOPLE FRIEND
// PEOPLE names Alex, who is signed in on the phone, and Mira's token. FRIEND is a
// second copy of the app, where Mira signs in.
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { _android as android } from 'playwright';

const [app, server, out, people, friend] = process.argv.slice(2);
const { mira, alexId, room: roomName } = JSON.parse(readFileSync(people, 'utf8'));
const adb = (...words) => execFileSync('adb', words, { maxBuffer: 1 << 26 });
const shell = (...words) => adb('shell', ...words).toString();
let count = 0;
const picture = (name) => {
  writeFileSync(`${out}/call-${String(++count).padStart(2, '0')}-${name}.png`, adb('exec-out', 'screencap', '-p'));
  console.log('picture', name);
};
const pause = (ms) => new Promise((done) => setTimeout(done, ms));
const until = async (what, test, seconds = 30) => {
  for (const end = Date.now() + seconds * 1000; Date.now() < end; await pause(400)) {
    const found = await test();
    if (found) return found;
  }
  throw new Error(`waited ${seconds} s for ${what}`);
};
const mirasServer = async (method, path, body) => {
  const answer = await fetch(server + path, {
    method,
    headers: { Authorization: `Bearer ${mira}`, 'Content-Type': 'application/json' },
    body: body && JSON.stringify(body),
  });
  if (!answer.ok) throw new Error(`${method} ${path}: ${answer.status} ${await answer.text()}`);
  return answer.status === 204 ? null : answer.json();
};
const seat = async () => (await mirasServer('GET', '/api/bootstrap')).voice_members.find((one) => one.user.id === alexId);

/** Where something of Android's own is: a question, a notification. */
const onPhone = (words, seconds = 20) =>
  until(words, () => {
    shell('uiautomator', 'dump', '/sdcard/screen.xml');
    const screen = shell('cat', '/sdcard/screen.xml');
    const at = [...screen.matchAll(/<node [^>]*>/g)].map(([node]) => node).find((node) => words.test(node.match(/ text="([^"]*)"/)[1]) || words.test(node.match(/ content-desc="([^"]*)"/)[1]));
    return at?.match(/bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"/)?.slice(1).map(Number);
  }, seconds);
const pressOnPhone = async (words, seconds) => {
  const spot = await onPhone(words, seconds);
  shell('input', 'tap', String((spot[0] + spot[2]) >> 1), String((spot[1] + spot[3]) >> 1));
};
const service = () => shell('dumpsys', 'activity', 'services', app);
const inCall = () => /CallService/.test(service());

const [device] = await android.devices();
let page;
const faults = [];
const open = async () => {
  page = await (await device.webView({ pkg: app }, { timeout: 90_000 })).page();
  page.setDefaultTimeout(30_000);
  page.on('pageerror', (error) => faults.push(String(error)));
  page.on('console', (line) => line.type() === 'error' && faults.push(line.text().slice(0, 300)));
};
await open();
const flx = (name) => page.locator(`[data-flx^="${name}"]`).locator('visible=true').first();

/** The first picture that moves in the page. */
const moving = () => page.evaluate(() => [...document.querySelectorAll('video')].map((one) => [one.videoWidth, one.videoHeight, one.currentTime]).find(([width, , time]) => width > 0 && time > 0));

/** One part after the other, also when one fails: a run takes minutes. */
let failed = 0;
const part = async (name, work) => {
  try {
    await work();
    console.log('passed:', name);
  } catch (error) {
    failed++;
    console.log('FAILED:', name, String(error).slice(0, 700));
    picture('failed');
    console.log('what the page shows:', (await page.locator('body').innerText().catch(() => '')).slice(0, 800));
  }
};

// "Pixel Launcher isn't responding", from the emulator's slow start.
await pressOnPhone(/^wait$/i, 3).catch(() => {});

await part('into a room', async () => {
  // Into a room; Android asks for the microphone.
  const room = page.getByText(roomName, { exact: true }).last();
  // Relay opens in the channel it was left in, which lies over the list.
  if (await room.evaluate((one) => Boolean(one.closest('[inert]')))) shell('input', 'keyevent', 'BACK');
  await room.click();
  await pause(4000);
  picture('microphone-question');
  await pressOnPhone(/while using the app/i);
  await until('Alex in the room', seat);
  await until('the call for Android', inCall);
  await pause(3000);
  picture('in-the-room');
  console.log(shell('dumpsys', 'audio').split('\n').filter((line) => /mode|communication|focus.*relay/i.test(line)).slice(0, 40).join('\n'));
  console.log(service().match(/isForeground=true.*/)?.[0]);
});

await part('camera', async () => {
  // The camera, shown to the person as the others get it.
  await page.locator('button[aria-label*="camera" i]').locator('visible=true').first().click();
  await pause(1000);
  picture('camera-choice');
  const toggle = flx('relay.camera-preview.toggle');
  if (await toggle.isVisible()) await toggle.click();
  await pressOnPhone(/while using the app/i);
  console.log('own camera:', await until('a picture of the camera', moving, 40));
  await pause(2000);
  picture('camera');
  if (await page.locator('button[aria-label*="share" i]').locator('visible=true').count()) throw new Error('a button to share the screen');
});

await part('in the background', async () => {
  // On with another app in front, and over from the notification.
  shell('input', 'keyevent', 'HOME');
  await pause(12_000);
  if (!(await seat()) || !inCall()) throw new Error('the call ended in the background');
  shell('cmd', 'statusbar', 'expand-notifications');
  await pause(1500);
  picture('notification');
  // The clock in it never rests, which uiautomator waits for: by its place on this phone.
  shell('input', 'tap', '540', '856');
  await until('the end of the call', async () => !(await seat()) && !inCall());
  shell('cmd', 'statusbar', 'collapse');
  await pause(1000);
});

await part('a call on a locked phone', async () => {
  // Mira calls while the phone lies there, locked.
  const call = () => mirasServer('POST', '/api/private-calls', { peer_id: alexId });
  shell('input', 'keyevent', 'SLEEP');
  await pause(1500);
  await call();
  await onPhone(/^answer$/i, 25);
  picture('ringing-locked');
  await pressOnPhone(/^answer$/i);
  const taken = await until('Alex in the private call', seat, 60);
  console.log('answered:', Boolean(taken.private_call_id ?? true));
  await until('the call for Android', inCall);
  await pause(3000);
  picture('answered');
  shell('wm', 'dismiss-keyguard');
  shell('am', 'start', '-W', '-n', `${app}/io.github.thebengine.relay.MainActivity`);
  await flx('channel.channel-view.dm-channel-view.button.open-call-sheet').click();
  await pause(2000);
  picture('private-call');
  await page.evaluate(() => window.__relayHangUp());
  await until('the end of the call', async () => !(await seat()) && !inCall());
});

await part('saying no on a locked phone', async () => {
  shell('input', 'keyevent', 'SLEEP');
  await pause(1500);
  const { id } = await mirasServer('POST', '/api/private-calls', { peer_id: alexId });
  await pressOnPhone(/^decline$/i, 25);
  const rings = async () => (await mirasServer('GET', '/api/bootstrap')).social.calls.some((one) => one.id === id && one.state === 'ringing');
  await until('the end of the ringing', async () => !(await rings()), 15);
});

await part('a friend with a camera', async () => {
  shell('input', 'keyevent', 'WAKEUP');
  shell('am', 'start', '-W', '-n', `${friend}/io.github.thebengine.relay.MainActivity`);
  const hers = await (await device.webView({ pkg: friend }, { timeout: 90_000 })).page();
  hers.setDefaultTimeout(45_000);
  const press = (text) => hers.getByText(text, { exact: true }).last().click();
  await press('Continue as guest');
  await press('Saved servers and other options');
  await press('Sign in to a server');
  const field = hers.locator('[role=dialog] input:not([type=password])').last();
  await field.fill(server);
  await press('Continue');
  await hers.locator('input[type=password]').last().fill('Only-For-This-Test-2026!');
  await field.fill('Mira');
  await press('Sign in');
  await hers.locator('[aria-label*="The Commons"]').first().click();
  // She has to say yes to a server without encryption before she can call there.
  await press('general');
  await press('Accept and continue');
  await pause(1500);
  shell('input', 'keyevent', 'BACK');
  await pause(1500);
  await press(roomName);
  await pause(6000);
  picture('friend-enters');
  await hers.locator('button[aria-label*="camera" i]').locator('visible=true').first().click();
  await pause(8000);
  picture('friend');
  shell('am', 'start', '-W', '-n', `${app}/io.github.thebengine.relay.MainActivity`);
  await pause(1500);
  // From the conversation with Mira to the community's rooms.
  shell('input', 'keyevent', 'BACK');
  await pause(1500);
  await page.locator('[aria-label*="The Commons"]').first().click();
  await pause(1500);
  const room = page.getByText(roomName, { exact: true }).last();
  if (await room.evaluate((one) => Boolean(one.closest('[inert]')))) shell('input', 'keyevent', 'BACK');
  await room.click();
  console.log("friend's camera:", await until("the friend's picture", moving, 60));
  await pause(3000);
  picture('with-a-friend');
  const both = (await mirasServer('GET', '/api/bootstrap')).voice_members;
  if (both.length !== 2) throw new Error(`${both.length} people in the call`);
});

if (faults.length) console.log('faults of the page:\n' + [...new Set(faults)].slice(0, 20).join('\n'));
await device.close();
process.exit(failed ? 1 : 0);
