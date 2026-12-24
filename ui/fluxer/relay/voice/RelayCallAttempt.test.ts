// SPDX-License-Identifier: AGPL-3.0-or-later
import {describe, expect, it} from 'vitest';
import {RelayCallAttempt} from './RelayCallAttempt';
import {RelayCallState} from './RelayCallState';

function setup() {
	const told: Array<string> = [];
	let emit: (value: unknown) => void = () => undefined;
	const host = {
		call: async () => null,
		subscribe: (_topic: string, handler: (value: never) => void) => {
			emit = handler as (value: unknown) => void;
			return () => undefined;
		},
	};
	const attempt = new RelayCallAttempt(new RelayCallState(), () => host, {
		wait: () => told.push('wait'),
		joinTimeStarts: () => told.push('join'),
		over: () => told.push('over'),
	});
	const phases = (...list: Array<string>) => {
		for (const phase of list) emit({type: 'state', phase});
		return told.splice(0);
	};
	return {attempt, phases};
}

describe('RelayCallAttempt', () => {
	it('waits while it rings and gives joining its own time', () => {
		const {attempt, phases} = setup();
		attempt.begin();
		expect(phases('ringing', 'ringing')).toEqual(['wait']);
		expect(attempt.underWay).toBe(true);
		expect(phases('joining', 'connecting', 'connected')).toEqual(['join']);
		expect(attempt.underWay).toBe(false);
	});

	it('ends when a call is declined or a room refused, not when a running call ends', () => {
		const {attempt, phases} = setup();
		attempt.begin();
		expect(phases('ringing', 'idle')).toEqual(['wait', 'over']);
		attempt.begin();
		expect(phases('joining', 'idle')).toEqual(['over']);
		attempt.begin();
		expect(phases('joining', 'connected', 'idle')).toEqual([]);
	});

	it('does not take the end of the last call for the end of this one', () => {
		const {attempt, phases} = setup();
		attempt.begin();
		phases('ringing');
		// Hung up and called again before Relay's answer came.
		attempt.begin();
		expect(phases('idle')).toEqual([]);
		expect(phases('ringing', 'idle')).toEqual(['wait', 'over']);
	});
});
