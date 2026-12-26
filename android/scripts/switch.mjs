// Turns the person's switch for notifications, as Relay's settings keep it: switch.mjs APP on|off
import { _android as android } from 'playwright';

const [app, to] = process.argv.slice(2);
const [device] = await android.devices();
try {
  const page = await (await device.webView({ pkg: app })).page();
  const answer = await page.evaluate(async (on) => {
    // The page takes its stores out of its own window; a frame of the same place has them.
    const frame = document.body.appendChild(document.createElement('iframe'));
    const wait = (request) => new Promise((done, failed) => { request.onsuccess = () => done(request.result); request.onerror = () => failed(request.error); });
    const base = await wait(frame.contentWindow.indexedDB.open('fluxer-app-storage'));
    const store = base.transaction('entries', 'readwrite').objectStore('entries');
    const all = await wait(store.getAll());
    const entry = all.find((one) => one.key === 'Notification');
    if (!entry) return { missing: all.map((one) => one.id) };
    const text = typeof entry.value === 'string';
    const value = text ? JSON.parse(entry.value) : entry.value;
    value.relayNotificationsEnabled = on;
    await wait(store.put({ ...entry, value: text ? JSON.stringify(value) : value }));
    base.close();
    frame.remove();
    return { id: entry.id, text };
  }, to === 'on');
  console.log(`switch ${to}:`, JSON.stringify(answer));
  if (answer.missing) process.exitCode = 1;
} finally {
  await device.close();
}
