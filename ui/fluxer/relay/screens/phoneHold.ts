// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Holding a finger on a message opens a sheet from the bottom, sometimes right
// under the finger. Lifting it must not choose what happens to lie there.

import {onPhone} from '../host/RelayPhone';

/** Fluxer opens its sheets after half a second (LongPressable). */
const HOLD_MS = 400;
/** A lifted finger's click comes at once. */
const CLICK_AFTER_MS = 100;

export function startPhoneHold(): void {
	if (!onPhone) return;
	let held: {target: Node; from: number; to: number} | null = null;
	document.addEventListener(
		'touchstart',
		(event) => {
			held = event.target instanceof Node ? {target: event.target, from: event.timeStamp, to: Infinity} : null;
		},
		{capture: true, passive: true},
	);
	document.addEventListener(
		'touchend',
		(event) => {
			if (held) held.to = event.timeStamp;
		},
		{capture: true, passive: true},
	);
	document.addEventListener(
		'click',
		(event) => {
			if (!held || !event.isTrusted || !(event.target instanceof Node)) return;
			if (held.to - held.from < HOLD_MS || event.timeStamp - held.to > CLICK_AFTER_MS) return;
			if (event.target.contains(held.target) || held.target.contains(event.target)) return;
			event.preventDefault();
			event.stopImmediatePropagation();
		},
		{capture: true},
	);
}
