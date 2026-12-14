// SPDX-License-Identifier: AGPL-3.0-or-later
import {describe, expect, it} from 'vitest';
import {accountEntry} from './AccountEntry';
import type {FlowView} from './FlowTypes';

function view(...ids: Array<string>): FlowView {
	return {
		title: 'Relay',
		blocks: [],
		fields: [],
		actions: ids.map((id) => ({id, label: id, enabled: true, variant: 'primary'})),
	};
}

describe('Relay account entry', () => {
	it.each(['register', 'sign_in'] as const)('runs %s and opens Friends only once', (intent) => {
		const entry = accountEntry(intent);
		const start = view('register', 'sign_in', 'join');
		expect(entry.take(start)).toBe(intent);
		expect(entry.take(start)).toBeUndefined();
		expect(entry.take(view('cancel_sign_in'))).toBeUndefined();
		expect(entry.take(view('host', 'join', 'friends'))).toBe('friends');
		expect(entry.take(view('friends'))).toBeUndefined();
	});

	it('uses a restored account and leaves other dialogs alone', () => {
		expect(accountEntry('sign_in').take(view('friends'))).toBe('friends');
		expect(accountEntry().take(view('friends', 'host', 'join'))).toBeUndefined();
	});

	it('respects disabled actions, confirmations and cancellation', () => {
		const entry = accountEntry('register');
		const screen = view('register', 'friends');
		screen.actions[0]!.enabled = false;
		screen.actions[1]!.confirm = {title: 'Confirm', body: 'Continue?', label: 'OK'};
		expect(entry.take(screen)).toBeUndefined();
		entry.cancel();
		expect(entry.take(view('register', 'friends'))).toBeUndefined();
	});
});
