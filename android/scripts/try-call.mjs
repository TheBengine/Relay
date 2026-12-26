// A call on the phone (see try.sh): try-call.mjs APP SERVER OUT PEOPLE
// PEOPLE names the tokens of Alex, who is signed in on the phone, and of Mira.
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { _android as android } from 'playwright';

const [app, server, out, people] = process.argv.slice(2);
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
const soundMode = () => shell('dumpsys', 'audio').match(/(?:mMode|[Mm]ode(?: \([^)]*\))?)[ =:]+(\w+)/)?.[0];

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
  await pause(1500);
  picture('room');
  await flx('voice.voice-lobby-bottom-sheet.full-width.connect').click();
  await pause(2500);
  picture('microphone-question');
  await pressOnPhone(/while using the app/i);
  await until('Alex in the room', seat);
  await until('the call for Android', inCall);
  await pause(3000);
  picture('in-the-room');
  console.log(soundMode(), service().match(/isForeground=true.*/)?.[0]);
});

await part('camera', async () => {
  // The camera, shown to the person as the others get it.
  const enter = flx('voice.voice-lobby-bottom-sheet.full-width.enter-call');
  if (await enter.isVisible()) await enter.click();
  await pause(1500);
  picture('call-view');
  await page.locator('button[aria-label*="camera" i]').locator('visible=true').first().click();
  await pause(1000);
  picture('camera-choice');
  const toggle = flx('relay.camera-preview.toggle');
  if (await toggle.isVisible()) await toggle.click();
  await pressOnPhone(/while using the app/i);
  const moving = () => page.evaluate(() => [...document.querySelectorAll('video')].map((one) => [one.videoWidth, one.videoHeight, one.currentTime]).find(([width, , time]) => width > 0 && time > 0));
  console.log('own camera:', await until('a picture of the camera', moving, 40));
  await pause(2000);
  picture('camera');
});

await part('in the background', async () => {
  // On with another app in front, and over from the notification.
  shell('input', 'keyevent', 'HOME');
  await pause(12_000);
  if (!(await seat()) || !inCall()) throw new Error('the call ended in the background');
  shell('cmd', 'statusbar', 'expand-notifications');
  await pause(1500);
  picture('notification');
  await pressOnPhone(/^hang up$/i);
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
  picture('answered');
});

if (faults.length) console.log('faults of the page:\n' + [...new Set(faults)].slice(0, 20).join('\n'));
await device.close();
process.exit(failed ? 1 : 0);
