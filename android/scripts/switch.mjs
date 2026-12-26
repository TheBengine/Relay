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
    const work = base.transaction('entries', 'readwrite');
    const store = work.objectStore('entries');
    const all = await wait(store.getAll());
    // Nothing is kept while the switch stands as it came; then it is made like the
    // person's other settings.
    let entry = all.find((one) => one.key === 'Notification');
    if (!entry) {
      const like = all.find((one) => one.id.includes('::') && one.key === 'Slowmode');
      entry = { ...like, id: like.id.replace('Slowmode', 'Notification'), key: 'Notification', value: typeof like.value === 'string' ? '{}' : {} };
    }
    const text = typeof entry.value === 'string';
    const value = text ? JSON.parse(entry.value) : { ...entry.value };
    value.relayNotificationsEnabled = on;
    // The frame must not go before the change is kept.
    await new Promise((done, failed) => {
      work.oncomplete = done;
      work.onabort = () => failed(work.error);
      store.put({ ...entry, value: text ? JSON.stringify(value) : value });
    });
    base.close();
    frame.remove();
    return { ...entry, value };
  }, to === 'on');
  console.log(`switch ${to}:`, JSON.stringify(answer));
} finally {
  await device.close();
}
