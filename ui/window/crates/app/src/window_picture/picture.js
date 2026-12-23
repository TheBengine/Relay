// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/boot_state/{BootDomFrame,BootFrameImages,BootFrameInput,BootRevealSignal,BootStateWebStore}.ts
// Copies the page into the browser's database, encrypted, and takes away the copy that page/window_picture.js shows.

const MARKER = 'relay:window-picture:accounts', STORE = 'pictures', SCROLL = 'data-boot-frame-scroll';
const MAX_ACCOUNTS = 10, MAX_AGE = 30 * 24 * 60 * 60 * 1000, MAX_BYTES = 48 * 1024 * 1024;
const MAX_IMAGE_BYTES = 384 * 1024, MAX_IMAGE_EDGE = 512, IMAGE_FETCH_MS = 150, IMAGE_DECODE_MS = 150;
const TRANSIENT = '[data-flx="channel.typing-users.div"], [data-flx^="channel.message-action-bar"], [role="tooltip"]';

const build = () => document.querySelector('meta[name="relay-window-build"]')?.content;
const settle = (request) =>
	new Promise((resolve, reject) => {
		request.onsuccess = () => resolve(request.result);
		request.onerror = () => reject(request.error);
	});
const done = (transaction) =>
	new Promise((resolve, reject) => {
		transaction.oncomplete = () => resolve();
		transaction.onerror = transaction.onabort = () => reject(transaction.error);
	});

async function withStore(run) {
	const open = indexedDB.open('relay-window-picture', 1);
	open.onupgradeneeded = () => open.result.createObjectStore(STORE);
	const db = await settle(open);
	try {
		const transaction = db.transaction(STORE, 'readwrite');
		const finished = done(transaction);
		const answer = await run(transaction.objectStore(STORE));
		await finished;
		return answer;
	} finally {
		db.close();
	}
}

function marked() {
	try {
		const accounts = JSON.parse(localStorage.getItem(MARKER) ?? '[]');
		return Array.isArray(accounts) ? accounts : [];
	} catch {
		return [];
	}
}

function mark(accounts) {
	if (accounts.length === 0) localStorage.removeItem(MARKER);
	else localStorage.setItem(MARKER, JSON.stringify(accounts));
}

const visible = (rect) =>
	rect.width > 0 && rect.height > 0 && rect.bottom > 0 && rect.right > 0 && rect.top < innerHeight && rect.left < innerWidth;

function rasterize(source, {width, height, naturalWidth, naturalHeight, scale: own, fit, position}) {
	const canvas = document.createElement('canvas');
	canvas.width = width;
	canvas.height = height;
	try {
		let [drawWidth, drawHeight] = [width, height];
		if (fit !== 'fill') {
			let scale = Math.min(width / naturalWidth, height / naturalHeight);
			if (fit === 'cover') scale = Math.max(width / naturalWidth, height / naturalHeight);
			if (fit === 'none') scale = own;
			if (fit === 'scale-down') scale = Math.min(scale, own);
			drawWidth = naturalWidth * scale;
			drawHeight = naturalHeight * scale;
		}
		const [x, y] = position.split(' ');
		const offset = (value, space) =>
			value.endsWith('%') ? (space * Number.parseFloat(value)) / 100 : Number.parseFloat(value) * own;
		canvas
			.getContext('2d')
			.drawImage(source, offset(x, width - drawWidth), offset(y, height - drawHeight), drawWidth, drawHeight);
		const webp = canvas.toDataURL('image/webp', 1);
		return webp.startsWith('data:image/webp;') ? webp : canvas.toDataURL('image/png');
	} catch {
		return null;
	}
}

/// A picture of another address may not be read from the page, so it is fetched once more.
async function rasterizeFetched(image, layout, signal) {
	try {
		const response = await fetch(image.currentSrc, {mode: 'cors', cache: 'force-cache', signal});
		if (!response.ok) return null;
		const bitmap = await createImageBitmap(await response.blob());
		const data = rasterize(bitmap, layout);
		bitmap.close();
		return data;
	} catch {
		return null;
	}
}

/// Puts the pictures that show into the copy; answers them, or null when they take too much room.
async function copyImages(source, clone, prepare) {
	const copies = Array.from(clone.querySelectorAll('img'));
	const originals = Array.from(source.querySelectorAll('img'), (image, index) => {
		const rect = image.getBoundingClientRect();
		return {image, copy: copies[index], rect, shows: visible(rect)};
	});
	prepare();
	const kept = originals.filter(
		({copy, shows}) => copy && clone.contains(copy) && (shows || copy.closest('[data-flx-message-id]') !== null),
	);
	const captured = new Map(), warmed = new Set();
	let bytes = 0;
	const signal = AbortSignal.timeout(IMAGE_FETCH_MS);
	const copyOne = async ({image, copy, rect, shows}) => {
		const original = image.getAttribute('src');
		if (!original || !image.complete || image.naturalWidth === 0 || rect.width <= 0 || rect.height <= 0) return;
		const width = Math.min(MAX_IMAGE_EDGE, Math.ceil(rect.width * devicePixelRatio));
		const height = Math.min(MAX_IMAGE_EDGE, Math.ceil(rect.height * devicePixelRatio));
		const {objectFit: fit, objectPosition: position} = getComputedStyle(image);
		const {naturalWidth, naturalHeight} = image;
		const layout = {width, height, naturalWidth, naturalHeight, scale: width / rect.width, fit, position};
		const key = `${image.currentSrc}|${width}|${height}|${fit}|${position}`;
		if (!captured.has(key)) {
			const direct = rasterize(image, layout);
			captured.set(key, direct === null ? rasterizeFetched(image, layout, signal) : Promise.resolve(direct));
		}
		const data = await captured.get(key);
		if (data === null) return;
		const cost = data.length + (shows && !warmed.has(data) ? data.length : 0);
		if (bytes + cost > MAX_IMAGE_BYTES) return;
		bytes += cost;
		if (shows) warmed.add(data);
		copy.removeAttribute('srcset');
		copy.removeAttribute('sizes');
		copy.setAttribute('src', data);
		copy.setAttribute('loading', 'eager');
	};
	for (const shows of [true, false]) await Promise.all(kept.filter((entry) => entry.shows === shows).map(copyOne));
	const shown = new Set(kept.filter(({shows}) => shows).map(({copy}) => copy.getAttribute('src')).filter(Boolean));
	const embedded = [...Array.from(clone.querySelectorAll('img[src]'), (image) => image.getAttribute('src')), ...shown];
	const total = embedded.reduce((sum, src) => sum + (src.startsWith('data:') ? src.length : 0), 0);
	return total <= MAX_IMAGE_BYTES ? Array.from(shown) : null;
}

function markScrollPositions(source, clone) {
	const copies = clone.querySelectorAll('*');
	source.querySelectorAll('*').forEach((element, index) => {
		const {scrollTop, scrollLeft} = element;
		if (scrollTop !== 0 || scrollLeft !== 0 || element.hasAttribute('data-fluxer-scroll-container'))
			copies[index]?.setAttribute(SCROLL, `${scrollTop},${scrollLeft}`);
	});
}

/// Messages far above what shows are left out.
function trimHistory(source, clone) {
	const [outer, within] = ['[data-flx="channel.messages.scroller"]', '[data-flx="channel.messages.scroller-inner"]'];
	const scroller = source.querySelector(outer), copy = clone.querySelector(outer);
	const inner = scroller?.querySelector(within), copyInner = copy?.querySelector(within);
	if (!inner || !copyInner) return;
	const view = scroller.getBoundingClientRect();
	const children = Array.from(inner.children);
	const first = children.findIndex((child) => child.getBoundingClientRect().bottom >= view.top - view.height);
	if (first <= 0) return;
	const removed = children[first].getBoundingClientRect().top - children[0].getBoundingClientRect().top;
	for (const child of Array.from(copyInner.children).slice(0, first)) child.remove();
	copy.setAttribute(SCROLL, `${Math.max(0, scroller.scrollTop - removed)},${scroller.scrollLeft}`);
}

/// Nothing in the copy runs, loads or holds what the person wrote.
function makeInert(clone) {
	for (const element of clone.querySelectorAll(`script, noscript, ${TRANSIENT}`)) element.remove();
	for (const element of clone.querySelectorAll('iframe, video, audio, source'))
		for (const name of ['src', 'srcdoc', 'autoplay']) element.removeAttribute(name);
	for (const image of clone.querySelectorAll('img[src^="blob:"]')) image.removeAttribute('src');
	for (const editable of clone.querySelectorAll('[contenteditable="true"]')) {
		const paragraph = document.createElement('p');
		paragraph.className = editable.firstElementChild?.className ?? '';
		paragraph.append(document.createElement('br'));
		editable.replaceChildren(paragraph);
	}
	for (const input of clone.querySelectorAll('input, textarea')) {
		input.removeAttribute('value');
		input.textContent = '';
	}
	for (const element of clone.querySelectorAll('[autofocus]')) element.removeAttribute('autofocus');
}

async function copyPage(systemDark) {
	const root = document.getElementById('root');
	if (!root?.firstElementChild) return null;
	const clone = root.cloneNode(true);
	markScrollPositions(root, clone);
	const images = await copyImages(root, clone, () => {
		trimHistory(root, clone);
		makeInert(clone);
	});
	if (images === null) return null;
	const page = document.documentElement;
	return JSON.stringify({
		b: build(),
		p: location.pathname,
		w: innerWidth,
		h: innerHeight,
		r: devicePixelRatio,
		d: systemDark ?? null,
		c: Array.from(page.classList).filter((name) => name !== 'window-focused'),
		s: page.getAttribute('style') ?? '',
		l: Array.from(document.querySelectorAll('link[rel="stylesheet"][href]')).filter((link) => link.sheet).map((link) => ({
			href: link.getAttribute('href'),
			integrity: link.getAttribute('integrity'),
		})),
		t: Array.from(document.head.querySelectorAll('style'), (style) => style.textContent ?? ''),
		f: Array.from(document.fonts)
			.filter((face) => face.status === 'loaded')
			.map((face) => [face.family, face.weight, face.style]),
		i: images,
		x: clone.innerHTML,
	});
}

/// `still_wanted` is asked again before anything is written: the person may have signed out meanwhile.
export async function keep(account, systemDark, stillWanted) {
	if (!build() || !crypto.subtle) return;
	const json = await copyPage(systemDark);
	if (json === null || !stillWanted()) return;
	const plain = new TextEncoder().encode(json);
	if (plain.byteLength > MAX_BYTES) return;
	const packed = await new Response(new Blob([plain]).stream().pipeThrough(new CompressionStream('deflate-raw'))).arrayBuffer();
	const key = await crypto.subtle.generateKey({name: 'AES-GCM', length: 256}, false, ['encrypt', 'decrypt']);
	const iv = crypto.getRandomValues(new Uint8Array(12));
	const additionalData = new TextEncoder().encode(`${build()}|${account}`);
	const ciphertext = await crypto.subtle.encrypt({name: 'AES-GCM', iv, additionalData}, key, packed);
	if (!stillWanted()) return;
	const accounts = [...marked().filter((other) => other !== account), account].slice(-MAX_ACCOUNTS);
	await withStore(async (store) => {
		store.put({build: build(), key, iv, ciphertext, writtenAt: Date.now()}, account);
		const [names, records] = await Promise.all([settle(store.getAllKeys()), settle(store.getAll())]);
		names.forEach((name, index) => {
			if (accounts.includes(name) && Date.now() - records[index].writtenAt <= MAX_AGE) return;
			store.delete(name);
			if (accounts.includes(name)) accounts.splice(accounts.indexOf(name), 1);
		});
	});
	if (stillWanted()) mark(accounts);
	else await forget(account);
}

export async function forget(account) {
	if (!marked().includes(account)) return;
	mark(marked().filter((other) => other !== account));
	await withStore((store) => settle(store.delete(account)));
}

export const kept_accounts = () => marked();
export const was_shown = () => performance.getEntriesByName('fluxer:boot:frame-shown').length > 0;

/// What the picture depends on besides the messages.
export function screen() {
	const scroller = document.querySelector('[data-flx="channel.messages.scroller"]');
	const above = scroller ? scroller.scrollHeight - scroller.clientHeight - scroller.scrollTop : 0;
	return JSON.stringify([location.pathname, innerWidth * devicePixelRatio, innerHeight * devicePixelRatio, Math.round(above)]);
}

const holder = () => window.__FLUXER_BOOT_FRAME__;
export const is_shown = () => holder() !== undefined;

/// Another page than the one in the picture shows, or nobody is signed in.
export function drop() {
	holder()?.drop();
	delete window.__FLUXER_BOOT_FRAME__;
}

const nextFrame = () => new Promise((resolve) => requestAnimationFrame(resolve));

async function decodeImages(deadline) {
	const left = deadline - performance.now();
	const images = Array.from(document.querySelectorAll('#root img[src]')).filter((image) => visible(image.getBoundingClientRect()));
	if (images.length === 0 || left <= 0) return;
	const decoded = Promise.all(images.map((image) => image.decode().catch(() => undefined)));
	await Promise.race([decoded, new Promise((resolve) => setTimeout(resolve, left))]);
}

/// The window is drawn below the picture: shows it, and does what was pressed and written meanwhile.
export async function reveal() {
	if (!is_shown()) return;
	const deadline = performance.now() + IMAGE_DECODE_MS;
	await nextFrame();
	await nextFrame();
	await decodeImages(deadline);
	await holder()?.whenInputSettled();
	const held = holder()?.release();
	delete window.__FLUXER_BOOT_FRAME__;
	if (held) await replay(held.inputs);
}

const editor = () => document.querySelector('#root [data-channel-textarea]');
const byName = (owner, flx, index) => owner.querySelectorAll(`[data-flx="${CSS.escape(flx)}"]`)[index] ?? null;

function targetOf({composer, identity, flx, index, innerIndex}) {
	if (composer) return editor();
	if (identity !== null) {
		const [name, value] = identity;
		const owner = document.querySelector(`#root [${CSS.escape(name)}="${CSS.escape(value)}"]`);
		if (owner === null || flx === null || owner.getAttribute('data-flx') === flx) return owner;
		return byName(owner, flx, innerIndex);
	}
	return flx === null ? null : byName(document.getElementById('root'), flx, index);
}

const lineText = (node) =>
	node.nodeType === 3 ? node.textContent : Array.from(node.childNodes, (child) => (child.nodeName === 'BR' ? (child.nextSibling ? '\n' : '') : lineText(child))).join('');
const textOf = (field) => Array.from(field.childNodes, lineText).join('\n');

function select(field, anchor, focus) {
	const find = (offset) => {
		let left = offset;
		for (const line of field.childNodes) {
			const walker = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
			while (walker.nextNode()) {
				if (left <= walker.currentNode.length) return [walker.currentNode, left];
				left -= walker.currentNode.length;
			}
			if (left === 0) return [line, line.childNodes.length];
			left -= 1;
		}
		return [field, field.childNodes.length];
	};
	getSelection().setBaseAndExtent(...find(anchor), ...find(focus));
}

/// Written as the person would, so that the text field takes it as its own.
function write({text, anchor, focus, focused}) {
	const field = editor();
	if (field === null || (!text && !focused)) return;
	if (textOf(field) !== text) {
		field.focus({preventScroll: true});
		getSelection().selectAllChildren(field);
		document.execCommand('delete');
		text.split('\n').forEach((line, index) => {
			if (index > 0) document.execCommand('insertLineBreak');
			if (line) document.execCommand('insertText', false, line);
		});
	}
	if (!focused) return;
	field.focus({preventScroll: true});
	const from = anchor ?? text.length;
	select(field, from, focus ?? from);
}

function press(entry, target) {
	const buttons = [1, 4, 2][entry.button] ?? 0;
	const {shiftKey, ctrlKey, altKey, metaKey, button, detail} = entry;
	const init = {shiftKey, ctrlKey, altKey, metaKey, button, detail, bubbles: true, cancelable: true, composed: true, clientX: entry.x, clientY: entry.y};
	if (entry.type === 'dblclick') return void target.dispatchEvent(new MouseEvent('dblclick', init));
	const pointer = {pointerId: 1, isPrimary: true, pointerType: 'mouse'};
	target.dispatchEvent(new PointerEvent('pointerdown', {...init, ...pointer, buttons}));
	if (target.dispatchEvent(new MouseEvent('mousedown', {...init, buttons})))
		target.closest('button, a[href], input, textarea, [tabindex]')?.focus({preventScroll: true});
	target.dispatchEvent(new PointerEvent('pointerup', {...init, ...pointer, buttons: 0}));
	target.dispatchEvent(new MouseEvent('mouseup', {...init, buttons: 0}));
	target.dispatchEvent(new MouseEvent(entry.type, {...init, buttons: 0}));
}

function moveFocus(backward) {
	const elements = Array.from(
		document.querySelectorAll('#root button, #root a[href], #root input, #root textarea, #root [tabindex], #root [contenteditable="true"]'),
	).filter((element) => element.tabIndex >= 0 && !element.matches(':disabled, [inert] *') && element.getClientRects().length > 0);
	const next = elements.indexOf(document.activeElement) + (backward ? -1 : 1);
	elements[(next + elements.length) % elements.length]?.focus({preventScroll: true});
}

function type(entry, target) {
	const active = document.activeElement;
	const recipient = active instanceof HTMLElement && active !== document.body ? active : target;
	const event = new KeyboardEvent(entry.type, {...entry, bubbles: true, cancelable: true, composed: true});
	const allowed = (recipient ?? window).dispatchEvent(event);
	if (!allowed) return;
	if (entry.type === 'keydown' && entry.key === 'Tab') moveFocus(entry.shiftKey);
	if (entry.type === 'keydown' && entry.key === 'Enter' && recipient?.matches('button, a[href]')) recipient.click();
	if (entry.type === 'keyup' && entry.key === ' ' && recipient?.matches('button')) recipient.click();
}

async function replay(inputs) {
	let pending = null, applied = null, sent = null;
	const apply = () => {
		if (pending !== null && pending !== applied && pending.text !== sent) write(pending);
		applied = pending;
	};
	for (const entry of inputs) {
		try {
			if (entry.kind === 'composer') {
				pending = entry;
			} else if (entry.kind === 'scroll') {
				const target = targetOf(entry.target);
				if (target !== null) {
					target.scrollTop += entry.top;
					target.scrollLeft += entry.left;
				}
			} else if (entry.kind === 'send') {
				if (pending === null || pending.text === sent) continue;
				apply();
				// The text field, and the page around it, take the text a little later.
				await nextFrame();
				const field = editor();
				if (field === null || textOf(field) !== pending.text) throw new Error('the text field did not take the held text');
				sent = pending.text;
				type({...entry, type: 'keydown', key: 'Enter', code: 'Enter', keyCode: 13}, field);
			} else {
				apply();
				const target = targetOf(entry.target);
				if (entry.kind === 'key') type(entry, target);
				else if (target !== null) press(entry, target);
			}
		} catch (error) {
			console.warn('[WindowPicture] a held input was not repeated', entry.kind, error);
		}
	}
	try {
		apply();
	} catch (error) {
		console.warn('[WindowPicture] the held text was not put back', error);
	}
}
