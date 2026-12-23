// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/boot_state/{BootDomFrame,BootFrameImages}.ts, without the types

const build = document.querySelector('meta[name="relay-boot-state"]')?.content ?? 'dev';
const TRANSIENT_UI_SELECTOR = '[data-flx="channel.typing-users.div"], [data-flx^="channel.message-action-bar"], [role="tooltip"]';
const STRIPPED_SELECTOR = `script, noscript, ${TRANSIENT_UI_SELECTOR}`;
const INERT_MEDIA_SELECTOR = 'iframe, video, audio, source';
const EDITABLE_SELECTOR = '[contenteditable="true"]';
const UNSTORED_ROOT_CLASSES = new Set(['window-focused']);
function markScrollPositions(source, clone) {
	const sourceElements = source.querySelectorAll('*');
	const cloneElements = clone.querySelectorAll('*');
	for (let index = 0; index < sourceElements.length; index += 1) {
		const element = sourceElements[index];
		if (element.scrollTop === 0 && element.scrollLeft === 0 && !element.hasAttribute('data-fluxer-scroll-container')) {
			continue;
		}
		cloneElements[index]?.setAttribute('data-boot-frame-scroll', `${element.scrollTop},${element.scrollLeft}`);
	}
}
function trimHistoryAboveViewport(source, clone) {
	const selector = '[data-flx="channel.messages.scroller"]';
	const innerSelector = '[data-flx="channel.messages.scroller-inner"]';
	const scroller = source.querySelector(selector);
	const inner = scroller?.querySelector(innerSelector);
	const clonedScroller = clone.querySelector(selector);
	const clonedInner = clonedScroller?.querySelector(innerSelector);
	if (scroller == null || inner == null || clonedScroller == null || clonedInner == null)
		return;
	const viewport = scroller.getBoundingClientRect();
	const children = Array.from(inner.children);
	const firstKept = children.findIndex((child) => child.getBoundingClientRect().bottom >= viewport.top - viewport.height);
	if (firstKept <= 0)
		return;
	const removedHeight = children[firstKept].getBoundingClientRect().top - children[0].getBoundingClientRect().top;
	for (const child of Array.from(clonedInner.children).slice(0, firstKept))
		child.remove();
	clonedScroller.setAttribute('data-boot-frame-scroll', `${Math.max(0, scroller.scrollTop - removedHeight)},${scroller.scrollLeft}`);
}
function loadedFontFaces() {
	return Array.from(document.fonts)
		.filter((face) => face.status === 'loaded')
		.map((face) => [face.family, face.weight, face.style]);
}
function makeInert(clone) {
	for (const element of clone.querySelectorAll(STRIPPED_SELECTOR)) {
		element.remove();
	}
	for (const element of clone.querySelectorAll(INERT_MEDIA_SELECTOR)) {
		element.removeAttribute('src');
		element.removeAttribute('srcdoc');
		element.removeAttribute('autoplay');
	}
	for (const image of clone.querySelectorAll('img')) {
		if (image.getAttribute('src')?.startsWith('blob:')) {
			image.removeAttribute('src');
		}
	}
	for (const editable of clone.querySelectorAll(EDITABLE_SELECTOR)) {
		const paragraph = document.createElement('p');
		paragraph.className = editable.firstElementChild?.className ?? '';
		paragraph.append(document.createElement('br'));
		editable.replaceChildren(paragraph);
	}
	for (const input of clone.querySelectorAll('input, textarea')) {
		input.removeAttribute('value');
		input.textContent = '';
	}
	for (const element of clone.querySelectorAll('[autofocus]')) {
		element.removeAttribute('autofocus');
	}
}
function stylesheetLinks() {
	return Array.from(document.querySelectorAll('link[rel="stylesheet"][href]'));
}
function captureStylesheets(links) {
	return links.map((link) => ({ href: link.getAttribute('href') ?? '', integrity: link.getAttribute('integrity') }));
}
/** The screen as text, for the script in the page that shows it at the next start (`scripts/page.py`). */
export async function capture(systemDark) {
	const root = document.getElementById('root');
	if (root === null || root.firstElementChild === null) {
		return null;
	}
	const clone = root.cloneNode(true);
	markScrollPositions(root, clone);
	const images = await captureFrameImages(root, clone, () => {
		trimHistoryAboveViewport(root, clone);
		makeInert(clone);
	});
	if (images === null)
		return null;
	const frame = {
		b: build,
		p: location.pathname,
		w: window.innerWidth,
		h: window.innerHeight,
		r: window.devicePixelRatio,
		d: systemDark ?? null,
		c: Array.from(document.documentElement.classList).filter((name) => !UNSTORED_ROOT_CLASSES.has(name)),
		s: document.documentElement.getAttribute('style') ?? '',
		l: captureStylesheets(stylesheetLinks()),
		t: Array.from(document.head.querySelectorAll('style'), (style) => style.textContent ?? ''),
		f: loadedFontFaces(),
		i: images,
		x: clone.innerHTML,
	};
	return JSON.stringify(frame);
}

const IMAGE_SOURCE = 'data-boot-frame-image-source';
const MAX_IMAGE_BYTES = 384 * 1024;
const MAX_IMAGE_EDGE = 512;
const CAPTURE_FETCH_BUDGET_MS = 150;
function rasterize(source, layout) {
	const { width, height, naturalWidth, naturalHeight, fit, position } = layout;
	const canvas = document.createElement('canvas');
	canvas.width = width;
	canvas.height = height;
	try {
		const context = canvas.getContext('2d');
		if (context === null)
			return null;
		let drawWidth = width;
		let drawHeight = height;
		if (fit !== 'fill') {
			let scale = Math.min(width / naturalWidth, height / naturalHeight);
			if (fit === 'cover')
				scale = Math.max(width / naturalWidth, height / naturalHeight);
			if (fit === 'none')
				scale = layout.scale;
			if (fit === 'scale-down')
				scale = Math.min(scale, layout.scale);
			drawWidth = naturalWidth * scale;
			drawHeight = naturalHeight * scale;
		}
		const [x, y] = position.split(' ');
		const offset = (value, space) => value.endsWith('%') ? (space * Number.parseFloat(value)) / 100 : Number.parseFloat(value) * layout.scale;
		context.drawImage(source, offset(x, width - drawWidth), offset(y, height - drawHeight), drawWidth, drawHeight);
		const webp = canvas.toDataURL('image/webp', 1);
		return webp.startsWith('data:image/webp;') ? webp : canvas.toDataURL('image/png');
	}
	catch {
		return null;
	}
	finally {
		canvas.width = 0;
		canvas.height = 0;
	}
}
async function captureFrameImages(source, clone, prepare) {
	const originals = Array.from(source.querySelectorAll('img'), (image, index) => {
		const rect = image.getBoundingClientRect();
		const visible = rect.bottom > 0 &&
			rect.top < innerHeight &&
			rect.right > 0 &&
			rect.left < innerWidth &&
			rect.width > 0 &&
			rect.height > 0;
		return { image, index, rect, visible };
	}).sort((left, right) => Number(right.visible) - Number(left.visible));
	const copies = Array.from(clone.querySelectorAll('img'));
	prepare();
	const retained = originals.filter(({ index, visible }) => {
		const copy = copies[index];
		return copy !== undefined && clone.contains(copy) && (visible || copy.closest('[data-flx-message-id]') !== null);
	});
	const warmed = new Set();
	const controller = new AbortController();
	const timer = setTimeout(() => controller.abort(), CAPTURE_FETCH_BUDGET_MS);
	const captured = new Map();
	let bytes = 0;
	try {
		for (const visible of [true, false])
			await Promise.all(retained
				.filter((entry) => entry.visible === visible)
				.map(async ({ image, index, rect, visible }) => {
				const copy = copies[index];
				if (!copy || !image.complete || image.naturalWidth === 0 || rect.width <= 0 || rect.height <= 0)
					return;
				const width = Math.min(MAX_IMAGE_EDGE, Math.ceil(rect.width * devicePixelRatio));
				const height = Math.min(MAX_IMAGE_EDGE, Math.ceil(rect.height * devicePixelRatio));
				const style = getComputedStyle(image);
				const layout = {
					width,
					height,
					naturalWidth: image.naturalWidth,
					naturalHeight: image.naturalHeight,
					scale: width / rect.width,
					fit: style.objectFit,
					position: style.objectPosition,
				};
				const original = image.getAttribute('src');
				if (!original)
					return;
				const cacheKey = `${image.currentSrc}|${width}|${height}|${layout.fit}|${layout.position}`;
				let pending = captured.get(cacheKey);
				if (!pending) {
					pending = (async () => {
						const direct = rasterize(image, layout);
						if (direct !== null)
							return direct;
						try {
							const response = await fetch(image.currentSrc, {
								mode: 'cors',
								cache: 'force-cache',
								signal: controller.signal,
							});
							if (!response.ok)
								return null;
							const bitmap = await createImageBitmap(await response.blob());
							try {
								return rasterize(bitmap, layout);
							}
							finally {
								bitmap.close();
							}
						}
						catch {
							return null;
						}
					})();
					captured.set(cacheKey, pending);
				}
				const data = await pending;
				if (data === null)
					return;
				const cost = data.length + (visible && !warmed.has(data) ? data.length : 0);
				if (bytes + cost > MAX_IMAGE_BYTES)
					return;
				bytes += cost;
				if (visible)
					warmed.add(data);
				copy.removeAttribute('srcset');
				copy.removeAttribute('sizes');
				copy.setAttribute('src', data);
				copy.setAttribute('loading', 'eager');
				if (!original.startsWith('data:'))
					copy.setAttribute(IMAGE_SOURCE, original);
			}));
	}
	finally {
		clearTimeout(timer);
		controller.abort();
	}
	const visibleSources = new Set();
	for (const { index, visible } of retained) {
		const source = copies[index]?.getAttribute('src');
		if (visible && source)
			visibleSources.add(source);
	}
	const embedded = Array.from(clone.querySelectorAll('img[src]'), (image) => image.getAttribute('src'));
	embedded.push(...visibleSources);
	const total = embedded.reduce((bytes, source) => bytes + (source.startsWith('data:') ? source.length : 0), 0);
	return total <= MAX_IMAGE_BYTES ? Array.from(visibleSources) : null;
}
function retainFrameImages(frame, live, signal) {
	if (signal.aborted)
		return;
	const sources = new Map();
	for (const image of frame.querySelectorAll(`img[${IMAGE_SOURCE}]`)) {
		const original = image.getAttribute(IMAGE_SOURCE);
		const data = image.getAttribute('src');
		const rect = image.getBoundingClientRect();
		const area = rect.width * rect.height;
		if (original !== null && data !== null && area >= (sources.get(original)?.area ?? 0))
			sources.set(original, { data, area });
	}
	const pending = new Map();
	const finish = () => {
		if (pending.size > 0)
			return;
		clearTimeout(timer);
		observer.disconnect();
		signal.removeEventListener('abort', cancel);
	};
	const cancel = () => {
		for (const lease of pending.values()) {
			lease.restore();
			lease.stop();
		}
	};
	const observer = new MutationObserver(() => {
		for (const [image, lease] of pending) {
			if (!image.isConnected || image.getAttribute('src') !== lease.data)
				lease.stop();
		}
	});
	const timer = setTimeout(() => {
		for (const lease of pending.values())
			lease.stop();
	}, 10_000);
	observer.observe(live, { childList: true, subtree: true, attributes: true, attributeFilter: ['src'] });
	signal.addEventListener('abort', cancel, { once: true });
	for (const image of live.querySelectorAll('img')) {
		const original = image.getAttribute('src');
		const snapshot = original === null ? undefined : sources.get(original);
		if (snapshot === undefined || (image.complete && image.naturalWidth > 0))
			continue;
		const { data } = snapshot;
		const srcset = image.getAttribute('srcset');
		const sizes = image.getAttribute('sizes');
		const loading = new Image();
		const lease = {
			data,
			restore: () => {
				if (image.getAttribute('src') !== data)
					return;
				image.setAttribute('src', original);
				if (srcset !== null)
					image.setAttribute('srcset', srcset);
			},
			stop: () => {
				pending.delete(image);
				loading.removeAttribute('src');
				loading.removeAttribute('srcset');
				finish();
			},
		};
		pending.set(image, lease);
		image.removeAttribute('srcset');
		image.src = data;
		if (srcset !== null)
			loading.srcset = srcset;
		if (sizes !== null)
			loading.sizes = sizes;
		loading.src = original;
		void loading
			.decode()
			.then(() => {
			if (pending.get(image) === lease && !signal.aborted && image.isConnected)
				lease.restore();
		}, () => undefined)
			.finally(lease.stop);
	}
	finish();
}

const FRAME = () => document.getElementById('fluxer-boot-frame');

function visibleImages() {
	return Array.from(document.images).filter((image) => {
		const rect = image.getBoundingClientRect();
		const there = rect.width > 0 && rect.height > 0 && rect.bottom > 0 && rect.right > 0;
		return image.getAttribute('src') != null && there && rect.top < innerHeight && rect.left < innerWidth;
	});
}

/** The live window's pictures are ready to be seen, or `deadline` (`performance.now()`) has come. */
export async function decode_visible_images(deadline, retain, signal) {
	if (signal.aborted) return;
	const frame = FRAME();
	const live = document.getElementById('root');
	if (retain && frame !== null && live !== null) retainFrameImages(frame, live, signal);
	const warmed = new Set(
		Array.from(frame?.querySelectorAll('img') ?? [], (image) =>
			image.complete && image.naturalWidth > 0 ? image.currentSrc : '',
		),
	);
	const pending = visibleImages().filter(
		(image) => !frame?.contains(image) && !(image.complete && warmed.has(image.currentSrc)),
	);
	const remaining = deadline - performance.now();
	if (pending.length === 0 || remaining <= 0) return;
	await new Promise((resolve) => {
		const timer = setTimeout(resolve, remaining);
		signal.addEventListener('abort', resolve, {once: true});
		Promise.all(pending.map((image) => image.decode().catch(() => undefined))).then(() => {
			clearTimeout(timer);
			resolve();
		});
	});
}

export function frame_was_shown() {
	return performance.getEntriesByName('fluxer:boot:frame-shown').length > 0;
}

/** Resolves when the picture shows, or never will. */
export async function when_frame_settled() {
	await window.__FLUXER_BOOT_FRAME__?.settled;
}

export async function when_input_settled() {
	await window.__FLUXER_BOOT_FRAME__?.whenInputSettled();
}

export function input_is_held() {
	return document.documentElement.hasAttribute('data-boot-frame-input-held');
}

/** Takes the picture away; the answer is what was clicked and written on it. */
export function take_away(restored) {
	const controller = window.__FLUXER_BOOT_FRAME__;
	delete window.__FLUXER_BOOT_FRAME__;
	if (restored) return controller?.release() ?? undefined;
	controller?.drop();
	return undefined;
}

/** The addresses of the pictures on the screen (`captureVisibleImageSources`). */
export function visible_sources() {
	const sources = new Set();
	for (const image of document.images) {
		const source = image.getAttribute('src');
		if (source === null || source.startsWith('data:') || !image.complete || image.naturalWidth === 0) continue;
		const rect = image.getBoundingClientRect();
		if (rect.bottom <= 0 || rect.top >= innerHeight || rect.width === 0) continue;
		sources.add(source);
		if (sources.size === 1000) break;
	}
	return Array.from(sources);
}

export function warm_images(sources) {
	for (const source of sources.slice(0, 128)) {
		const image = new Image();
		image.decoding = 'async';
		image.src = source;
		image.decode().catch(() => undefined);
	}
}

const LAYOUT_TARGETS = '[data-message-id], [data-channel-id], [data-guild-id], [data-user-id], [data-flx]';

function layoutTarget(x, y) {
	const target = document.elementFromPoint(x, y)?.closest(LAYOUT_TARGETS);
	if (target == null) return '';
	const {messageId, channelId, guildId, userId, flx} = target.dataset;
	const rect = target.getBoundingClientRect();
	return `${messageId ?? channelId ?? guildId ?? userId ?? flx}@${Math.round(rect.left)},${Math.round(rect.top)}`;
}

/** What lies at 160 points of the window (`measureFrameLayout`). */
export function measure_layout() {
	const targets = [];
	for (let row = 0; row < 10; row += 1) {
		for (let column = 0; column < 16; column += 1) {
			targets.push(layoutTarget(((column + 0.5) * innerWidth) / 16, ((row + 0.5) * innerHeight) / 10));
		}
	}
	return targets.join('|');
}

/** Until the next picture is drawn; a hidden window draws none. */
export function next_frame() {
	return new Promise((resolve) => {
		const timer = setTimeout(resolve, 100);
		requestAnimationFrame(() => {
			clearTimeout(timer);
			resolve();
		});
	});
}

export function idle() {
	return new Promise((resolve) => requestIdleCallback(() => resolve(), {timeout: 1000}));
}
