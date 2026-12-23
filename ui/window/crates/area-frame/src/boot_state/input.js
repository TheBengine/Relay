// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/boot_state/BootFrameInput.ts, without the types

// `composer` is the text field of the live window: its text, its element, what puts a text and a selection into it, and Enter.

const logger = {warn: (text, about) => console.warn(`[BootFrameInput] ${text}`, about)};
function byFlx(owner, flx, index) {
	return owner.querySelectorAll(`[data-flx="${CSS.escape(flx)}"]`)[index] ?? null;
}
function resolveTarget(target, composer) {
	if (target.composer) {
		return composer?.root() ?? null;
	}
	if (target.identity !== null) {
		const [name, value] = target.identity;
		const owner = document.querySelector(`#root [${CSS.escape(name)}="${CSS.escape(value)}"]`);
		if (owner === null || target.flx === null || owner.getAttribute('data-flx') === target.flx) {
			return owner;
		}
		return byFlx(owner, target.flx, target.innerIndex);
	}
	const root = document.getElementById('root');
	return root === null || target.flx === null ? null : byFlx(root, target.flx, target.index);
}
function applyComposer(input, composer) {
	if (composer === null || !composer.ready()) {
		if (input.text.length > 0 || input.focused) logger.warn('The held composer input has no live composer', undefined);
		return;
	}
	const anchor = input.anchor === null ? input.text.length : input.anchor;
	composer.apply(input.text, input.focused, anchor, input.focus === null ? anchor : input.focus);
}
function replayClick(input, target) {
	const buttons = [1, 4, 2][input.button] ?? 0;
	const init = { ...input, bubbles: true, cancelable: true, composed: true, clientX: input.x, clientY: input.y };
	if (input.type === 'dblclick') {
		target.dispatchEvent(new MouseEvent('dblclick', init));
		return;
	}
	const pointer = { pointerId: 1, isPrimary: true, pointerType: 'mouse' };
	target.dispatchEvent(new PointerEvent('pointerdown', { ...init, ...pointer, buttons }));
	const allowFocus = target.dispatchEvent(new MouseEvent('mousedown', { ...init, buttons }));
	if (allowFocus)
		target.closest('button, a[href], input, textarea, [tabindex]')?.focus({ preventScroll: true });
	target.dispatchEvent(new PointerEvent('pointerup', { ...init, ...pointer, buttons: 0 }));
	target.dispatchEvent(new MouseEvent('mouseup', { ...init, buttons: 0 }));
	target.dispatchEvent(new MouseEvent(input.type, { ...init, buttons: 0 }));
}
function keyboardEvent(input) {
	const event = new KeyboardEvent(input.type, { ...input, bubbles: true, cancelable: true, composed: true });
	Object.defineProperty(event, 'which', { value: input.keyCode });
	return event;
}
function moveTabFocus(backward) {
	const elements = Array.from(document.querySelectorAll('#root button, #root a[href], #root input, #root textarea, #root [tabindex], #root [contenteditable="true"]')).filter((element) => element.tabIndex >= 0 && !element.matches(':disabled, [inert] *') && element.getClientRects().length > 0);
	const index = elements.indexOf(document.activeElement);
	const next = index + (backward ? -1 : 1);
	elements[(next + elements.length) % elements.length]?.focus({ preventScroll: true });
}
export function replay(input, composer, layoutMoved, flush) {
	if (input.overflow > 0)
		logger.warn('The boot frame input log is at its limit', { dropped: input.overflow });
	let submittedText = null;
	let submittedComposer = null;
	let appliedComposer = null;
	let pendingComposer = null;
	for (const entry of input.inputs) {
		try {
			if (entry.kind === 'scroll') {
				const target = resolveTarget(entry.target, composer);
				if (target !== null) {
					target.scrollTop += entry.top;
					target.scrollLeft += entry.left;
				}
				continue;
			}
			if (entry.kind === 'composer') {
				pendingComposer = entry;
				continue;
			}
			if (pendingComposer !== null && pendingComposer !== appliedComposer && pendingComposer.text !== submittedText) {
				applyComposer(pendingComposer, composer);
				appliedComposer = pendingComposer;
			}
			if (entry.kind === 'send') {
				if (pendingComposer !== null && pendingComposer === submittedComposer)
					continue;
				if (!composer?.ready() || pendingComposer === null)
					throw new Error('The held send has no live composer state');
				if (pendingComposer !== appliedComposer || composer.text() !== pendingComposer.text) {
					applyComposer(pendingComposer, composer);
					appliedComposer = pendingComposer;
				}
				submittedText = composer.text();
				submittedComposer = pendingComposer;
				composer.send(new KeyboardEvent('keydown', { ...entry, key: 'Enter', code: 'Enter', cancelable: true }));
				continue;
			}
			let target = resolveTarget(entry.target, composer);
			if (entry.kind === 'key') {
				const active = document.activeElement;
				const recipient = active instanceof HTMLElement && active !== document.body ? active : target;
				const allowed = (recipient === null ? window : recipient).dispatchEvent(keyboardEvent(entry));
				if (allowed && entry.type === 'keydown' && entry.key === 'Tab')
					moveTabFocus(entry.shiftKey);
				if (allowed && recipient?.matches('button, a[href]') && entry.key === 'Enter' && entry.type === 'keydown')
					recipient.click();
				if (allowed && recipient?.matches('button') && entry.key === ' ' && entry.type === 'keyup')
					recipient.click();
				flush();
				continue;
			}
			if (target === null && !layoutMoved && entry.target.identity === null && entry.target.flx === null) {
				const candidate = document.elementFromPoint(entry.x, entry.y);
				if (candidate instanceof HTMLElement && candidate.closest('#root'))
					target = candidate;
			}
			if (target === null) {
				logger.warn('A held input target is gone', { kind: entry.kind, target: entry.target });
				continue;
			}
			const recipient = target;
			replayClick(entry, recipient);
			flush();
		}
		catch (error) {
			logger.warn('Failed to replay a held input', { kind: entry.kind, error });
		}
	}
	if (pendingComposer !== null && pendingComposer !== appliedComposer && pendingComposer.text !== submittedText) {
		try {
			applyComposer(pendingComposer, composer);
		}
		catch (error) {
			logger.warn('Failed to restore the final held composer state', error);
		}
	}
}
