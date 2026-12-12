// Runs in the relay-web window before any script of the page.
//
// The page's gateway connection does not use the network: frames travel over
// the window's IPC channel to Relay's bridge. Every other WebSocket address
// keeps the browser's own implementation.
//
// Host to page: window.__relayWs.text(conn, text) and .close(conn, code, reason).
// Page to host: window.ipc.postMessage(JSON) with op ws.reset, ws.open,
// ws.text, ws.binary (base64) or ws.close.
(() => {
  'use strict';
  if (window.__relayWs) return;
  const NativeWebSocket = window.WebSocket;
  const post = (message) => window.ipc.postMessage(JSON.stringify(message));
  const sockets = new Map();
  // Connection numbers stay unique across page loads within one run.
  const base = (Math.floor(performance.timeOrigin) % 1000000000) * 1000;
  let count = 0;

  const isGateway = (address) => {
    try {
      const url = new URL(String(address), location.href);
      return url.host === location.host && url.pathname === '/gateway';
    } catch {
      return false;
    }
  };

  const toBase64 = (bytes) => {
    let binary = '';
    for (let offset = 0; offset < bytes.length; offset += 0x8000) {
      binary += String.fromCharCode.apply(null, bytes.subarray(offset, offset + 0x8000));
    }
    return btoa(binary);
  };

  class RelayGatewaySocket extends EventTarget {
    constructor(address) {
      super();
      this.url = new URL(String(address), location.href).href;
      this.readyState = 0;
      this.binaryType = 'blob';
      this.protocol = '';
      this.extensions = '';
      this.bufferedAmount = 0;
      this.onopen = null;
      this.onmessage = null;
      this.onclose = null;
      this.onerror = null;
      this._conn = base + ++count;
      // Frames that arrive before the open event has been delivered.
      this._early = [];
      sockets.set(this._conn, this);
      post({ op: 'ws.open', conn: this._conn });
      setTimeout(() => {
        if (this.readyState !== 0) return;
        this.readyState = 1;
        this._emit(new Event('open'));
        const early = this._early;
        this._early = null;
        for (const deliver of early) deliver();
      }, 0);
    }

    send(data) {
      if (this.readyState !== 1) {
        throw new DOMException('The connection is not open.', 'InvalidStateError');
      }
      if (typeof data === 'string') {
        post({ op: 'ws.text', conn: this._conn, text: data });
      } else if (data instanceof ArrayBuffer) {
        post({ op: 'ws.binary', conn: this._conn, data: toBase64(new Uint8Array(data)) });
      } else if (ArrayBuffer.isView(data)) {
        const bytes = new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
        post({ op: 'ws.binary', conn: this._conn, data: toBase64(bytes) });
      } else if (data instanceof Blob) {
        const conn = this._conn;
        data.arrayBuffer().then((buffer) => {
          post({ op: 'ws.binary', conn, data: toBase64(new Uint8Array(buffer)) });
        });
      }
    }

    close(code = 1000, reason = '') {
      if (this.readyState >= 2) return;
      this.readyState = 2;
      post({ op: 'ws.close', conn: this._conn });
      setTimeout(() => this._closed(code, reason, true), 0);
    }

    _emit(event) {
      this.dispatchEvent(event);
      const handler = this['on' + event.type];
      if (typeof handler === 'function') handler.call(this, event);
    }

    _text(text) {
      const deliver = () => {
        if (this.readyState === 1) this._emit(new MessageEvent('message', { data: text }));
      };
      if (this._early) this._early.push(deliver);
      else deliver();
    }

    _closed(code, reason, clean) {
      const deliver = () => {
        if (this.readyState === 3) return;
        this.readyState = 3;
        sockets.delete(this._conn);
        this._emit(new CloseEvent('close', { code, reason, wasClean: clean }));
      };
      if (this._early) this._early.push(deliver);
      else deliver();
    }
  }
  for (const [name, value] of [['CONNECTING', 0], ['OPEN', 1], ['CLOSING', 2], ['CLOSED', 3]]) {
    Object.defineProperty(RelayGatewaySocket, name, { value, enumerable: true });
    Object.defineProperty(RelayGatewaySocket.prototype, name, { value, enumerable: true });
  }

  window.WebSocket = new Proxy(NativeWebSocket, {
    construct(target, args) {
      return isGateway(args[0]) ? new RelayGatewaySocket(args[0]) : Reflect.construct(target, args);
    },
  });

  Object.defineProperty(window, '__relayWs', {
    value: Object.freeze({
      text(conn, text) {
        const socket = sockets.get(conn);
        if (socket) socket._text(text);
      },
      close(conn, code, reason) {
        const socket = sockets.get(conn);
        if (socket) socket._closed(code, reason, code === 1000);
      },
    }),
  });

  // Connections of an earlier page load are gone.
  post({ op: 'ws.reset' });
})();

// Relay never touches game controllers or other devices from this window.
// Chromium starts reading every connected controller (XInput, raw HID,
// Windows.Gaming.Input) as soon as a page asks for gamepads or listens for
// them, and some controllers change mode when read. So the page sees no
// Gamepad API, WebHID, WebUSB, Web Serial, Web Bluetooth or Web MIDI. The
// window's responses also carry a Permissions-Policy that turns them off.
(() => {
  'use strict';
  const hide = (target, name) => {
    try {
      Object.defineProperty(target, name, { configurable: true, enumerable: false, get: () => undefined, set: () => {} });
    } catch {
      // Already gone in this runtime.
    }
  };
  for (const name of ['getGamepads', 'requestMIDIAccess', 'hid', 'usb', 'serial', 'bluetooth']) {
    hide(Navigator.prototype, name);
    hide(navigator, name);
  }
  const blocked = new Set(['gamepadconnected', 'gamepaddisconnected']);
  const add = EventTarget.prototype.addEventListener;
  EventTarget.prototype.addEventListener = function (type, listener, options) {
    if (this === window && blocked.has(String(type))) return undefined;
    return add.call(this, type, listener, options);
  };
  hide(window, 'ongamepadconnected');
  hide(window, 'ongamepaddisconnected');
})();
