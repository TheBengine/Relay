// SPDX-License-Identifier: AGPL-3.0-or-later
//
// The strips behind the phone's clock and the bar at the bottom belong to the
// app, not to the page. The page tells the app which colour it has at the top,
// so that both look like one, in a light theme too.

import * as RouterUtils from '@app/features/navigation/utils/RouterUtils';
import {onPhone} from '../host/RelayPhone';

const MOVED_IN_MS = 350;

/** `rgb(…)` as Android reads it; null for a colour that lets others through. */
export function solidColor(css: string): string | null {
	const parts = css.match(/^rgba?\(([\d.]+),? ([\d.]+),? ([\d.]+)(?:,? ?\/? ?([\d.]+))?\)$/);
	if (!parts || (parts[4] !== undefined && Number(parts[4]) < 1)) return null;
	return `#${parts.slice(1, 4).map((part) => Math.round(Number(part)).toString(16).padStart(2, '0')).join('')}`;
}

function colorAtTop(): string | null {
	const shown = document.elementsFromPoint(window.innerWidth / 2, 1);
	for (const element of shown) {
		const color = solidColor(getComputedStyle(element).backgroundColor);
		if (color) return color;
	}
	return null;
}

export function startPhoneSurround(): void {
	if (!onPhone) return;
	const app = (globalThis as unknown as {relayHost: {postMessage(message: string): void}}).relayHost;
	let told = '';
	let timer: ReturnType<typeof setTimeout> | undefined;
	const look = () => {
		clearTimeout(timer);
		timer = setTimeout(() => {
			const color = colorAtTop();
			if (color && color !== told) app.postMessage(`surround ${(told = color)}`);
		}, MOVED_IN_MS);
	};
	RouterUtils.getHistory()?.listen(look);
	new MutationObserver(look).observe(document.documentElement, {attributes: true, attributeFilter: ['class', 'style']});
	look();
}
