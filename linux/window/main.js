// SPDX-License-Identifier: AGPL-3.0-or-later
// Relay's window on Linux.
//
// Windows has a browser surface that a program can put inside its own window
// (WebView2). This is the same browser engine as a small program of its own.
// Relay starts it, tells it what to show, and ends it. It decides nothing: the
// page's requests, its gateway frames, clicks on the tray icon and everything
// else go to Relay over the socket Relay gave it as file 3 (one JSON message
// per line). No port is opened.
//
// The other end is crates/relay-client/src/linux/window.rs.
'use strict';

const fs = require('node:fs');
const http = require('node:http');
const net = require('node:net');
const path = require('node:path');
const {
	app,
	BrowserWindow,
	clipboard,
	dialog,
	ipcMain,
	Menu,
	nativeImage,
	Notification,
	protocol,
	session,
	shell,
	Tray,
	WebContentsView,
} = require('electron');

const ORIGIN = 'http://relay.localhost';
const HOST = 'relay.localhost';
const BACKGROUND = '#111214';
const RELAY = 3;

/** The first message says what this program is for. It is waited for, since
 * some of it has to be set before the browser starts. */
function firstMessage() {
	const bytes = [];
	const one = Buffer.alloc(1);
	while (bytes.length < 1 << 20) {
		if (fs.readSync(RELAY, one, 0, 1, null) === 0) break;
		if (one[0] === 10) return JSON.parse(Buffer.from(bytes).toString('utf8'));
		bytes.push(one[0]);
	}
	throw new Error('Relay said nothing');
}

let start;
try {
	start = firstMessage();
} catch {
	// Not started by Relay.
	app.exit(2);
}

const relay = new net.Socket({fd: RELAY, readable: true, writable: true});
const tell = (message) => {
	if (!relay.destroyed) relay.write(JSON.stringify(message) + '\n');
};
// Without Relay there is nothing to show.
relay.on('error', () => app.exit(0));
relay.on('close', () => app.exit(0));
relay.on('end', () => app.exit(0));

app.setName('Relay');
app.commandLine.appendSwitch('lang', 'en-GB');
app.commandLine.appendSwitch('disable-background-networking');
app.commandLine.appendSwitch('disable-component-update');
app.commandLine.appendSwitch('disable-domain-reliability');
app.commandLine.appendSwitch('no-pings');
app.commandLine.appendSwitch('autoplay-policy', 'no-user-gesture-required');
if (start.profile) app.setPath('userData', start.profile);
// One Relay at a time is Relay's own work.
app.on('window-all-closed', () => {});
Menu.setApplicationMenu(null);
// Ctrl+C in a terminal and the end of the session reach Relay itself, which
// saves its state and then ends this program.
for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.on(signal, () => {});

function answerDialog() {
	const chosen = dialog.showMessageBoxSync({
		type: start.kind || 'warning',
		title: start.title,
		message: start.message,
		buttons: start.buttons,
		defaultId: start.default,
		cancelId: start.cancel,
		noLink: true,
	});
	relay.write(JSON.stringify({op: 'answer', button: chosen}) + '\n', () => app.exit(0));
}

const ownAddress = (address) => address === ORIGIN || address.startsWith(ORIGIN + '/');

const refused = (status) => new Response(null, {status, headers: {'cache-control': 'no-store'}});

/** One request of the page, answered by Relay over its private socket. */
async function serve(request) {
	const address = new URL(request.url);
	if (address.host !== HOST) return refused(403);
	const body = request.body ? Buffer.from(await request.arrayBuffer()) : null;
	const headers = {host: HOST, 'x-relay-window': start.secret};
	const type = request.headers.get('content-type');
	if (type) headers['content-type'] = type;
	const origin = request.headers.get('origin');
	if (origin) headers.origin = origin;
	if (body) headers['content-length'] = String(body.length);
	return new Promise((resolve) => {
		const asked = http.request(
			{socketPath: start.socket, method: request.method, path: address.pathname + address.search, headers},
			(answer) => {
				const parts = [];
				answer.on('data', (part) => parts.push(part));
				answer.on('error', () => resolve(refused(502)));
				answer.on('end', () => {
					const given = {};
					for (const name of ['content-type', 'cache-control', 'x-content-type-options', 'permissions-policy']) {
						if (answer.headers[name]) given[name] = answer.headers[name];
					}
					const empty = parts.length === 0 || [204, 205, 304].includes(answer.statusCode);
					resolve(new Response(empty ? null : Buffer.concat(parts), {status: answer.statusCode, headers: given}));
				});
			},
		);
		asked.on('error', () => resolve(refused(502)));
		asked.end(body ?? undefined);
	});
}

/** The keys Relay wants to know about: push to talk, and only in a call. */
let heldKeys = new Set();
let win = null;
let tray = null;
let recovery = null;
let recoveryItems = null;
/** Relay said that this is the end: a close is a real close. */
let ending = false;
const icon = () => nativeImage.createFromPath(path.join(__dirname, 'relay.png'));

function secure(contents) {
	contents.setWindowOpenHandler(({url}) => {
		if (/^https?:\/\//.test(url)) void shell.openExternal(url).catch(() => {});
		return {action: 'deny'};
	});
	contents.on('will-navigate', (event) => {
		if (!ownAddress(event.url)) event.preventDefault();
	});
	contents.on('will-attach-webview', (event) => event.preventDefault());
	contents.on('will-prevent-unload', (event) => event.preventDefault());
	contents.on('context-menu', (_event, at) => {
		// The page has its own menus; this one is for text it leaves alone.
		const {editFlags, isEditable, selectionText} = at;
		const items = isEditable
			? [
					{role: 'undo', enabled: editFlags.canUndo},
					{role: 'redo', enabled: editFlags.canRedo},
					{type: 'separator'},
					{role: 'cut', enabled: editFlags.canCut},
					{role: 'copy', enabled: editFlags.canCopy},
					{role: 'paste', enabled: editFlags.canPaste},
					{role: 'selectAll', enabled: editFlags.canSelectAll},
				]
			: selectionText.trim()
				? [{role: 'copy'}]
				: [];
		if (items.length) Menu.buildFromTemplate(items).popup({window: win});
	});
}

function openWindow() {
	win = new BrowserWindow({
		title: 'Relay',
		icon: icon(),
		width: start.width,
		height: start.height,
		minWidth: start.minWidth,
		minHeight: start.minHeight,
		useContentSize: true,
		show: false,
		backgroundColor: BACKGROUND,
		autoHideMenuBar: true,
		webPreferences: {
			preload: path.join(__dirname, 'preload.js'),
			sandbox: true,
			contextIsolation: true,
			nodeIntegration: false,
			webviewTag: false,
			spellcheck: false,
			// Calls, sounds and messages go on while the window is hidden.
			backgroundThrottling: false,
			devTools: Boolean(start.developer),
		},
	});
	if (start.maximized) win.maximize();
	if (!start.hidden) win.show();
	else win.hide();
	secure(win.webContents);
	win.on('page-title-updated', (event) => event.preventDefault());
	const seen = () => tell({op: 'visible', visible: win.isVisible() && !win.isMinimized()});
	for (const name of ['show', 'hide', 'minimize', 'restore']) win.on(name, seen);
	win.on('focus', () => tell({op: 'focus', focused: true}));
	win.on('blur', () => tell({op: 'focus', focused: false}));
	let waiting = null;
	const size = () => {
		clearTimeout(waiting);
		waiting = setTimeout(() => {
			if (win.isDestroyed() || win.isMinimized() || win.isFullScreen()) return;
			const [width, height] = win.getContentSize();
			tell({op: 'size', width, height, maximized: win.isMaximized()});
		}, 300);
	};
	for (const name of ['resize', 'maximize', 'unmaximize']) win.on(name, size);
	win.on('resize', placeRecovery);
	win.on('close', (event) => {
		if (ending) return;
		// Relay knows if it goes on behind the icon or ends.
		event.preventDefault();
		tell({op: 'close'});
	});
	win.webContents.on('render-process-gone', (_event, details) => tell({op: 'gone', reason: details.reason}));
	win.webContents.on('unresponsive', () => tell({op: 'hangs'}));
	win.webContents.on('before-input-event', (event, input) => {
		if (heldKeys.has(input.code) && !input.isAutoRepeat) tell({op: 'key', code: input.code, down: input.type === 'keyDown'});
		if (input.type !== 'keyDown') return;
		if (input.key === 'F5' || (input.control && !input.shift && !input.alt && input.key.toLowerCase() === 'r')) {
			event.preventDefault();
			win.webContents.reload();
		}
	});
	seen();
	load();
}

const load = () => void win.webContents.loadURL(ORIGIN + '/channels/@me').catch(() => {});

function present() {
	if (win.isMinimized()) win.restore();
	win.show();
	win.focus();
	win.moveTop();
}

function makeTray() {
	tray = new Tray(icon().resize({width: 32, height: 32, quality: 'best'}));
	tray.setToolTip('Relay');
	tray.on('click', () => tell({op: 'tray', chosen: 'open'}));
}

function trayMenu(items) {
	if (!tray) makeTray();
	tray.setContextMenu(
		Menu.buildFromTemplate(items.map(({id, label}) => ({label, click: () => tell({op: 'tray', chosen: id})}))),
	);
}

function placeRecovery() {
	if (!recovery) return;
	const [width, height] = win.getContentSize();
	recovery.setBounds({x: 0, y: 0, width, height});
}

/** What Relay says when the page cannot: shown over it, made without it. */
function showRecovery(items) {
	recoveryItems = items;
	if (!items) {
		if (recovery) {
			win.contentView.removeChildView(recovery);
			recovery.webContents.close();
			recovery = null;
			win.webContents.focus();
		}
		return;
	}
	if (recovery) {
		recovery.webContents.send('items', items);
		return;
	}
	recovery = new WebContentsView({
		webPreferences: {
			preload: path.join(__dirname, 'recovery-preload.js'),
			partition: 'recovery',
			sandbox: true,
			contextIsolation: true,
			spellcheck: false,
		},
	});
	recovery.setBackgroundColor(BACKGROUND);
	recovery.webContents.setWindowOpenHandler(() => ({action: 'deny'}));
	recovery.webContents.on('will-navigate', (event) => event.preventDefault());
	win.contentView.addChildView(recovery);
	placeRecovery();
	void recovery.webContents.loadFile(path.join(__dirname, 'recovery.html'));
}

let aside = false;

/** Make room for a question of the desktop, and come back after it. Hidden,
 * not minimized: on Wayland a window cannot end that by itself. */
function stepAside({aside: wanted}) {
	if (wanted === aside || (wanted && (!win.isVisible() || win.isMinimized()))) return;
	aside = wanted;
	if (wanted) win.hide();
	else if (!win.isVisible()) win.show();
}

const notices = new Map();

function notify({id, title, body}) {
	if (!Notification.isSupported()) return;
	const notice = new Notification({title, body, icon: icon(), silent: true});
	notices.set(id, notice);
	const done = () => notices.delete(id);
	notice.on('click', () => {
		done();
		tell({op: 'notification', id});
	});
	notice.on('close', done);
	notice.on('failed', done);
	notice.show();
	// Some desktops never say that a notification is gone.
	while (notices.size > 40) notices.delete(notices.keys().next().value);
}

const pictures = new Map();

/** A decoded picture of a call. Relay writes it into memory both can read and
 * does not touch that place again before the page is done with it. */
function frame({place, bytes, stream, slot, event}) {
	let file = pictures.get(place);
	if (file === undefined) {
		file = fs.openSync(place, 'r');
		pictures.set(place, file);
	}
	const pixels = new Uint8Array(bytes);
	if (fs.readSync(file, pixels, 0, bytes, 0) !== bytes) return;
	win.webContents.send('frame', {pixels: pixels.buffer, stream, slot, event});
}

function forget(place) {
	const file = pictures.get(place);
	if (file === undefined) return;
	pictures.delete(place);
	fs.closeSync(file);
}

const actions = {
	host: ({text}) => win.webContents.send('host', text),
	frame,
	forget: ({place}) => forget(place),
	load,
	present,
	hide: () => win.hide(),
	tray: ({items}) => trayMenu(items),
	keys: ({codes}) => void (heldKeys = new Set(codes)),
	copy: ({text}) => clipboard.writeText(text),
	badge: ({count}) => void app.setBadgeCount(count),
	notify,
	aside: stepAside,
	recovery: ({items}) => showRecovery(items),
	end: () => {
		ending = true;
		app.exit(0);
	},
};

function listen() {
	let rest = '';
	relay.setEncoding('utf8');
	relay.on('data', (text) => {
		const lines = (rest + text).split('\n');
		rest = lines.pop();
		for (const line of lines) {
			try {
				const message = JSON.parse(line);
				actions[message.op]?.(message);
			} catch (error) {
				tell({op: 'fault', text: String(error?.message ?? error)});
			}
		}
	});
}

function run() {
	const own = session.defaultSession;
	own.protocol.handle('http', serve);
	// Microphone, camera and screen sharing are Relay's own work, and the page
	// never talks to game controllers or other devices.
	const allowed = new Set(['fullscreen', 'clipboard-sanitized-write']);
	own.setPermissionRequestHandler((_contents, name, answer) => answer(allowed.has(name)));
	own.setPermissionCheckHandler((_contents, name) => allowed.has(name));
	// Its word lists would come from a server of Google's.
	own.setSpellCheckerEnabled(false);
	own.setSpellCheckerLanguages([]);
	own.setDevicePermissionHandler(() => false);
	own.setDisplayMediaRequestHandler(null);
	own.on('will-download', (event) => event.preventDefault());
	const fromPage = (event) => win && event.sender === win.webContents && ownAddress(event.senderFrame?.url ?? '');
	ipcMain.on('page', (event, text) => {
		if (fromPage(event) && event.senderFrame === win.webContents.mainFrame && typeof text === 'string') {
			tell({op: 'page', text});
		}
	});
	ipcMain.on('recovery', (event, chosen) => {
		if (!recovery || event.sender !== recovery.webContents) return;
		if (chosen === null) recovery.webContents.send('items', recoveryItems);
		else tell({op: 'recovery', chosen: String(chosen)});
	});
	openWindow();
	listen();
	tell({op: 'open'});
}

if (start) {
	void app.whenReady().then(start.op === 'dialog' ? answerDialog : run).catch((error) => {
		tell({op: 'fault', text: String(error?.stack ?? error)});
		relay.end(() => app.exit(1));
	});
}
