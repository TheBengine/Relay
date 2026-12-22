// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Enter in a Relay flow dialog. The main button often opens only when Relay
// has seen the last thing typed, so Enter waits a moment for that.

import type {FlowView} from './FlowTypes';

const STEP_MS = 30;
const TRIES = 15;

/** The text field a dialog starts in. */
export function firstTextField(view: FlowView | null): string | null {
	const field = view?.fields.find((f) => f.kind === 'text' || f.kind === 'password');
	return field?.id ?? null;
}

/** Runs the dialog's main action once it is enabled; gives up when it stays closed. */
export async function submitWhenReady(
	current: () => FlowView | null,
	run: (action: string) => void,
	wait: (ms: number) => Promise<void> = (ms) => new Promise((resolve) => setTimeout(resolve, ms)),
): Promise<boolean> {
	for (let tries = 0; tries < TRIES; tries++) {
		const main = current()?.actions.find((action) => action.variant === 'primary');
		if (!main || main.busy) return false;
		if (main.enabled) {
			run(main.id);
			return true;
		}
		await wait(STEP_MS);
	}
	return false;
}
