// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/{ErrorFallback,BootstrapErrorScreen}.tsx and app/BootstrapErrorMount.tsx
//
// What stands in the window after a panic. Nothing of the wasm can run then, so this is a script of the page
// itself (scripts/page.py puts it there), and works when the wasm or its script never came. Relay's program looks
// for these `data-flx` (crates/relay-client/src/page_health.js) and loads the page again or offers its own way out.
(() => {
	// Taken now: `dom::protect_storage` removes the names from the page.
	const {localStorage, indexedDB} = window;
	const sockets = new Set();
	let crashed = false;
	window.WebSocket = new Proxy(window.WebSocket, {
		construct(target, args) {
			if (crashed) throw new DOMException('The app crashed.', 'InvalidStateError');
			const socket = Reflect.construct(target, args);
			sockets.add(socket);
			socket.addEventListener('close', () => sockets.delete(socket));
			return socket;
		},
	});

	const make = (tag, attributes, ...children) => {
		const svg = tag === 'svg' || tag === 'rect' || tag === 'path';
		const element = svg ? document.createElementNS('http://www.w3.org/2000/svg', tag) : document.createElement(tag);
		for (const [name, value] of Object.entries(attributes)) element.setAttribute(name, value);
		element.append(...children);
		return element;
	};
	const div = (name, flx, ...children) => make('div', {class: name, 'data-flx': flx}, ...children);
	const own = (name) => `ErrorFallback.module__errorFallback${name}___UjEzan`, of = (name) => `Button.module__${name}___c2Z6YV`;
	const words = (text) => make('flx-i18n', {'data-flx': 'i18n.translation-safe-message.wrap-text-segments.flx-i18n'}, text);
	const button = (label, look, flx, run) => {
		const dots = ['', '--2', '--3'].map((n) => make('span', {class: of('spinnerItem'), 'data-flx': 'ui.button.button.span' + n}));
		const spinner = make('span', {class: of('spinner'), 'data-flx': 'ui.button.button.spinner'}, make('span', {class: of('spinnerInner'), 'data-flx': 'ui.button.button.spinner-inner'}, ...dots));
		const made = make('button', {type: 'button', tabindex: 0, 'data-flx': flx, 'data-focus-ring-managed': true, class: `${of('button')} ${of(look)}`},
			div('', 'ui.button.button.div', div(of('grid'), 'ui.button.button.grid',
				div(of('iconWrapper'), 'ui.button.button.icon-wrapper', words(label)),
				div(`${of('spinnerWrapper')} ${of('hidden')}`, 'ui.button.button.spinner-wrapper', spinner))));
		made.addEventListener('click', run);
		return made;
	};
	const icon = (flx) => make('svg', {viewBox: '0 0 512 512', role: 'img', 'data-flx': flx, 'aria-label': 'Relay application icon', class: own('Icon')},
		make('rect', {fill: 'var(--brand-primary)', height: 512, rx: 256, width: 512, 'data-flx': 'ui.icons.fluxer-icon.rect'}),
		make('path', {fill: 'var(--brand-primary-fill)', d: 'M121.272 233.143C107.829 233.143 96.5983 222.277 98.2527 208.935C100.041 194.517 103.743 182.243 109.359 172.114C118.044 156.724 129.321 145.524 143.187 138.514C157.206 131.505 171.987 128 187.53 128C203.073 128 217.168 131.505 229.816 138.514C242.616 145.371 257.473 155.886 274.387 170.057C285.816 179.657 294.806 186.514 301.359 190.629C308.063 194.59 315.53 196.571 323.759 196.571C337.016 196.571 347.454 191.848 355.073 182.4C358.706 177.895 361.421 172.385 363.218 165.87C366.904 152.504 377.243 140.8 391.107 140.8V140.8C404.499 140.8 415.745 151.539 414.202 164.842C412.521 179.332 408.811 191.661 403.073 201.829C394.387 217.219 383.035 228.419 369.016 235.429C354.997 242.438 340.216 245.943 324.673 245.943C309.13 245.943 294.959 242.667 282.159 236.114C269.359 229.41 254.578 218.667 237.816 203.886C226.844 194.286 217.93 187.505 211.073 183.543C204.216 179.429 196.673 177.371 188.444 177.371C176.101 177.371 165.892 181.638 157.816 190.171C153.612 194.613 150.564 200.623 148.673 208.202C145.336 221.569 135.05 233.143 121.272 233.143V233.143ZM121.272 371.2C107.829 371.2 96.5983 360.334 98.2527 346.993C100.041 332.574 103.743 320.3 109.359 310.171C118.044 294.781 129.321 283.581 143.187 276.571C157.206 269.562 171.987 266.057 187.53 266.057C203.073 266.057 217.168 269.562 229.816 276.571C242.616 283.429 257.473 293.943 274.387 308.114C285.816 317.714 294.806 324.571 301.359 328.686C308.063 332.648 315.53 334.629 323.759 334.629C337.016 334.629 347.454 329.905 355.073 320.457C358.706 315.952 361.421 310.442 363.218 303.927C366.904 290.561 377.243 278.857 391.107 278.857V278.857C404.499 278.857 415.745 289.597 414.202 302.899C412.521 317.389 408.811 329.718 403.073 339.886C394.387 355.276 383.035 366.476 369.016 373.486C354.997 380.495 340.216 384 324.673 384C309.13 384 294.959 380.724 282.159 374.171C269.359 367.467 254.578 356.724 237.816 341.943C226.844 332.343 217.93 325.562 211.073 321.6C204.216 317.486 196.673 315.429 188.444 315.429C176.101 315.429 165.892 319.695 157.816 328.229C153.612 332.67 150.564 338.68 148.673 346.259C145.336 359.626 135.05 371.2 121.272 371.2V371.2Z', 'data-flx': 'ui.icons.fluxer-icon.path'}));

	const copy = async (text) => {
		try {
			await navigator.clipboard.writeText(text);
		} catch {
			const field = make('textarea', {style: 'position:fixed;opacity:0'});
			field.value = text;
			document.body.append(field);
			field.select();
			document.execCommand('copy');
			field.remove();
		}
	};

	// features/platform/state/ResetClientState.ts with RESET_APP_DATA: everything but unsent drafts.
	const DRAFTS = 'Drafts', MIGRATION = 'fluxer:domain-migration', MIRROR = 'fluxer:app-storage-mirror:';
	const reset = async () => {
		await new Promise((done) => {
			const open = indexedDB.open('fluxer-app-storage');
			open.onerror = done;
			open.onsuccess = () => {
				try {
					const work = open.result.transaction('entries', 'readwrite'), cursors = work.objectStore('entries').openCursor();
					cursors.onsuccess = () => {
						const cursor = cursors.result;
						if (!cursor) return;
						if (cursor.value?.key !== DRAFTS) cursor.delete();
						cursor.continue();
					};
					work.oncomplete = work.onabort = work.onerror = done;
				} catch {
					done();
				}
			};
			setTimeout(done, 5000);
		});
		for (const name of Object.keys(localStorage)) {
			const kept = name === DRAFTS || name.startsWith(MIGRATION) || (name.startsWith(MIRROR) && name.endsWith('::' + DRAFTS));
			if (!kept) localStorage.removeItem(name);
		}
		// What is left of the wasm must not write its values back.
		Storage.prototype.setItem = () => {};
	};
	const again = () => location.reload();
	const resetAndReload = () => reset().catch((error) => console.warn('Resetting failed:', error)).finally(again);

	/** `shown`: the window was there already. */
	window.__relayCrash = (reason, shown) => {
		if (crashed) return;
		crashed = true;
		const error = reason instanceof Error ? reason : new Error(String(reason));
		// Relay's log takes errors from here.
		console.error('[relay] the interface stopped', error);
		for (const socket of [...sockets]) {
			try {
				socket.close(1000, 'crashed');
			} catch {}
		}
		const flx = shown ? 'app.error-fallback.' : 'app.bootstrap-error-screen.';
		const text = (words_, at, style) => make('p', {class: own('Description'), ...(style && {style}), 'data-flx': flx + at}, words_);
		const root = make('div', {id: 'root'}, shown
			? div(own('Container'), flx + 'div',
				icon(flx + 'fluxer-icon'),
				div(own('Content'), flx + 'div--2',
					make('h1', {class: own('Title'), 'data-flx': flx + 'h1'}, words('The app crashed')),
					text(words('Something went wrong and the app crashed. Try reloading or resetting the app.'), 'p')),
				div(own('Actions'), flx + 'div--3',
					button('Reload app', 'primary', flx + 'button.update', again),
					button('Copy stack trace', 'secondary', flx + 'button.copy-stack-trace', () => copy(error.stack || String(error))),
					button('Reset app data', 'danger', flx + 'button.clear-except', resetAndReload)))
			: div(own('Container'), flx + 'error-fallback-container',
				icon(flx + 'error-fallback-icon'),
				div(own('Content'), flx + 'error-fallback-content',
					make('h1', {class: own('Title'), 'data-flx': flx + 'error-fallback-title'}, words('Failed to start')),
					text(words('Relay failed to start properly. This could be due to corrupted data or a temporary issue.'), 'error-fallback-description'),
					text(error.message, 'error-fallback-description--2', 'font-size: 0.875rem; opacity: 0.8;')),
				div(own('Actions'), flx + 'error-fallback-actions',
					button('Try again', 'primary', flx + 'button.retry', again),
					button('Reset app data', 'danger', flx + 'button.reset', resetAndReload))));
		// The old page goes whole: what still runs of the wasm changes elements nobody sees.
		document.body.replaceChildren(root);
	};
})();
