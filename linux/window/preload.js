// SPDX-License-Identifier: AGPL-3.0-or-later
// The page's way to Relay. What the page itself runs before its own scripts is
// crates/relay-client/src/linux/page.js.
'use strict';

const {contextBridge, ipcRenderer} = require('electron');

if (window === window.top) {
	contextBridge.exposeInMainWorld('ipc', {
		postMessage: (text) => ipcRenderer.send('page', String(text)),
		listen: (heard) => void ipcRenderer.on('host', (_event, text) => heard(text)),
	});
	// Pictures are handed over, not copied, so they take another way.
	ipcRenderer.on('frame', (_event, frame) =>
		window.postMessage({relayPicture: frame}, location.origin, [frame.pixels]),
	);
}
