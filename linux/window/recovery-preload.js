// SPDX-License-Identifier: AGPL-3.0-or-later
'use strict';

const {contextBridge, ipcRenderer} = require('electron');

contextBridge.exposeInMainWorld('relay', {
	choose: (id) => ipcRenderer.send('recovery', id),
	listen: (heard) => void ipcRenderer.on('items', (_event, items) => heard(items)),
});
