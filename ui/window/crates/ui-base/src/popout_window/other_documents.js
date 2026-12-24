// SPDX-License-Identifier: AGPL-3.0-or-later

// Every window and frame has classes of its own, so an element of another window is no `Element` to `instanceof`,
// and Rust's `dyn_into` says no to it. From here on such an element, event or window counts by its own window's class.

let done = false;

function windowOf(value) {
	if (value.window === value) return value;
	const node = value.nodeType ? value : (value.target ?? value.view);
	if (!node) return null;
	if (node.window === node) return node;
	return (node.nodeType === 9 ? node : node.ownerDocument)?.defaultView ?? null;
}

export function recognise_other_documents() {
	if (done) return;
	done = true;
	const plain = Function.prototype[Symbol.hasInstance];
	const is = function (value) {
		if (plain.call(this, value)) return true;
		if (value === null || typeof value !== 'object') return false;
		try {
			const other = windowOf(value);
			if (!other || other === window) return false;
			const theirs = other[this.name];
			return typeof theirs === 'function' && theirs !== this && plain.call(theirs, value);
		} catch {
			return false; // A window of another site.
		}
	};
	const isFunction = function (value) {
		return this === Function ? typeof value === 'function' : plain.call(this, value);
	};
	Object.defineProperty(Function, Symbol.hasInstance, {value: isFunction, configurable: true});
	for (const base of [EventTarget, Event]) Object.defineProperty(base, Symbol.hasInstance, {value: is, configurable: true});
}
