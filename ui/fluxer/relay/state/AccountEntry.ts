// SPDX-License-Identifier: AGPL-3.0-or-later
import type {FlowView} from './FlowTypes';

export type AccountIntent = 'sign_in' | 'register';

/** One explicit start-screen click. Repeated host snapshots must never
 * reopen the browser or start another connection after a failed attempt. */
export function accountEntry(intent?: AccountIntent) {
	let next: AccountIntent | 'friends' | undefined = intent;
	return {
		cancel() {
			next = undefined;
		},
		take(view: FlowView) {
			if (!next) return;
			const available = (id: string) =>
				view.actions.some((a) => a.id === id && a.enabled && !a.busy && !a.confirm);
			// A restored account can already be on the destination step.
			if (available('friends')) {
				next = undefined;
				return 'friends';
			}
			if (next === 'friends' || !available(next)) return;
			const action = next;
			next = 'friends';
			return action;
		},
	};
}
