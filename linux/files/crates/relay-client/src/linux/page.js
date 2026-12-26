// Runs in Relay's window on Linux before every other script of the page. On
// Windows the browser surface gives the page these things itself: a channel to
// Relay (`window.ipc`) and the pictures of a call (`window.chrome.webview`).
(() => {
  'use strict';
  if (window !== window.top || !window.ipc) return;
  window.ipc.listen((text) => {
    const message = JSON.parse(text);
    if (message.kind === 'ws.text') window.__relayWs.text(message.conn, message.text);
    else if (message.kind === 'ws.close') window.__relayWs.close(message.conn, message.code, message.reason);
    else if (message.kind === 'deliver' && window.__relayHost) window.__relayHost.deliver(message.value);
  });
  const waiting = new Set();
  const surface = Object.freeze({
    addEventListener: (name, listener) => void (name === 'sharedbufferreceived' && waiting.add(listener)),
    removeEventListener: (name, listener) => void (name === 'sharedbufferreceived' && waiting.delete(listener)),
  });
  const chrome = window.chrome ?? {};
  Object.defineProperty(chrome, 'webview', { value: surface });
  if (!window.chrome) Object.defineProperty(window, 'chrome', { value: chrome });
  window.addEventListener('message', (event) => {
    const picture = event.source === window && event.data?.relayPicture;
    if (!picture) return;
    event.stopImmediatePropagation();
    const received = {
      additionalData: { stream: picture.stream, slot: picture.slot },
      getBuffer: () => picture.pixels,
    };
    for (const listener of waiting) listener(received);
    window.__relayHost?.deliver(JSON.parse(picture.event));
  }, true);
})();
