// SPDX-License-Identifier: AGPL-3.0-or-later
'use strict';

const main = document.querySelector('main');
let shown = '';

window.relay.listen((items) => {
	const now = JSON.stringify(items);
	if (!items || now === shown) return;
	shown = now;
	main.replaceChildren(
		...items.map(({kind, id, text}) => {
			const node = document.createElement({title: 'h1', button: 'button', main: 'button'}[kind] ?? 'p');
			node.textContent = text;
			if (kind === 'main' || kind === 'note') node.className = kind;
			if (id) node.addEventListener('click', () => window.relay.choose(id));
			return node;
		}),
	);
});
window.relay.choose(null);
