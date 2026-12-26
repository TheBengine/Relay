// The page's half of the way to Relay's core on Android. `relayHost` is the
// app's message channel; it exists only for Relay's own page.
(() => {
  const host = window.relayHost;

  // A picture of a call; `android/pictures.rs` packs it. The page takes it like
  // the shared memory it gets from the browser surface on Windows.
  const waiting = new Set();
  const surface = Object.freeze({
    addEventListener: (name, listener) => void (name === 'sharedbufferreceived' && waiting.add(listener)),
    removeEventListener: (name, listener) => void (name === 'sharedbufferreceived' && waiting.delete(listener)),
  });
  const chrome = window.chrome ?? {};
  Object.defineProperty(chrome, 'webview', { value: surface });
  if (!window.chrome) Object.defineProperty(window, 'chrome', { value: chrome });
  const picture = (bytes) => {
    const end = bytes.byteLength - 4;
    const length = new DataView(bytes).getUint32(end, true);
    const what = JSON.parse(new TextDecoder().decode(new Uint8Array(bytes, end - length, length)));
    const received = { additionalData: { stream: what.stream, slot: what.slot }, getBuffer: () => bytes };
    for (const listener of waiting) listener(received);
    window.__relayHost?.deliver(what.event);
  };

  // The person took a call on the phone's own notice. The page answers it with
  // its own button, so that it knows of the call like of any other. After a
  // start it first has to sign in and hear of the call.
  const answer = (until) => {
    const accept = document.querySelectorAll('[data-flx="voice.incoming-call-ui.actions"] button')[1];
    if (accept) accept.click();
    else if (Date.now() < until) setTimeout(answer, 200, until);
  };

  host.onmessage = (event) => {
    if (typeof event.data !== 'string') return picture(event.data);
    const message = JSON.parse(event.data);
    if (message.kind === 'ws.text') window.__relayWs.text(message.conn, message.text);
    else if (message.kind === 'ws.close') window.__relayWs.close(message.conn, message.code, message.reason);
    else if (message.kind === 'deliver' && window.__relayHost) window.__relayHost.deliver(message.value);
    else if (message.kind === 'answer') answer(Date.now() + 40000);
    else if (message.kind === 'hangup') window.__relayHangUp?.();
  };
  Object.defineProperty(window, 'ipc', { value: Object.freeze({ postMessage: (text) => host.postMessage(text) }) });

  // While Relay is away the core decides what to tell. The person's switch for
  // notifications is the page's; the core hears of it when the page goes away.
  const { indexedDB } = window; // taken now: the page removes the name
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden) return;
    const opening = indexedDB.open('fluxer-app-storage');
    // Not made yet: leave that to the page.
    opening.onupgradeneeded = () => opening.transaction.abort();
    opening.onsuccess = () => {
      const store = opening.result;
      try {
        store.transaction('entries').objectStore('entries').getAll().onsuccess = (event) => {
          const switches = event.target.result
            .filter((entry) => entry.key === 'Notification')
            .map((entry) => (typeof entry.value === 'string' ? JSON.parse(entry.value) : entry.value)?.relayNotificationsEnabled)
            .filter((on) => typeof on === 'boolean');
          // Nothing is kept while the switch stands as it came: on.
          host.postMessage(`notifications ${switches.length && !switches.includes(true) ? 'off' : 'on'}`);
        };
      } finally {
        store.close(); // once the reading is done
      }
    };
  });

  // The button that shares the screen has no menu beside it: Android asks what
  // to share, and the rest of the menu is for a PC. And a private call's strip
  // begins below the bar with the name, not behind it.
  const looks = new CSSStyleSheet();
  looks.replaceSync(`[data-flx="channel.channel-view.dm-channel-view.div--3"] { padding-top: 4.75rem !important }
    [data-flx$="settings-button.screen-share-settings-click"] { display: none !important }`);
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, looks];

  // Android shows the app a request without its body. The body goes ahead over
  // the message channel, and the request names it.
  const NAME = 'X-Relay-Body';
  const PIECE = 1 << 20;
  let next = 1;
  const own = (url) => new URL(url, location.href).origin === location.origin;
  const sendAhead = (bytes) => {
    const id = `${Date.now()}-${next++}`;
    for (let at = 0; at < bytes.byteLength || at === 0; at += PIECE) {
      const piece = bytes.slice(at, at + PIECE);
      let text = '';
      const view = new Uint8Array(piece);
      for (let i = 0; i < view.length; i += 0x8000) text += String.fromCharCode.apply(null, view.subarray(i, i + 0x8000));
      host.postMessage(`body ${id} ${at + PIECE >= bytes.byteLength ? 1 : 0} ${btoa(text)}`);
    }
    return id;
  };

  const fetchPage = window.fetch;
  window.fetch = async function (input, init) {
    const request = new Request(input, init);
    if (request.method === 'GET' || request.method === 'HEAD' || !own(request.url)) return fetchPage.call(window, input, init);
    const bytes = await request.arrayBuffer();
    if (!bytes.byteLength) return fetchPage.call(window, request.url, { method: request.method, headers: request.headers, signal: request.signal });
    const headers = new Headers(request.headers);
    headers.set(NAME, sendAhead(bytes));
    return fetchPage.call(window, request.url, { method: request.method, headers, signal: request.signal });
  };

  const { open, send } = XMLHttpRequest.prototype;
  const asked = new WeakMap();
  XMLHttpRequest.prototype.open = function (method, url, ...rest) {
    asked.set(this, { url, later: rest.length === 0 || rest[0] !== false });
    return open.call(this, method, url, ...rest);
  };
  XMLHttpRequest.prototype.send = function (body) {
    const { url, later } = asked.get(this) ?? {};
    if (body == null || !later || !own(url)) return send.call(this, body);
    const packed = new Response(body);
    const type = packed.headers.get('Content-Type');
    packed.arrayBuffer().then((bytes) => {
      if (this.readyState !== 1) return;
      if (type) this.setRequestHeader('Content-Type', type);
      this.setRequestHeader(NAME, sendAhead(bytes));
      send.call(this);
    });
    return undefined;
  };
})();
