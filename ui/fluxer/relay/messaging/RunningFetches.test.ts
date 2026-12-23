// SPDX-License-Identifier: AGPL-3.0-or-later

import {describe, expect, test} from 'vitest';
import {RunningFetches} from './RunningFetches';

function request() {
	let answer = (_messages: Array<string>) => {};
	const promise = new Promise<Array<string>>((resolve) => {
		answer = resolve;
	});
	return {promise, answer};
}

describe('messages that are being fetched', () => {
	test('are not asked for twice', () => {
		const fetches = new RunningFetches<Array<string>>();
		const first = request();
		fetches.add('general', 1, first.promise);
		expect(fetches.get('general', 1)).toBe(first.promise);
		expect(fetches.get('clips', 1)).toBeUndefined();
	});

	test('are asked for again after the messages were cleared', async () => {
		const fetches = new RunningFetches<Array<string>>();
		const old = request();
		fetches.add('general', 1, old.promise);
		// A new session with Relay clears the messages. The old answer will not be used.
		expect(fetches.get('general', 2)).toBeUndefined();

		const fresh = request();
		fetches.add('general', 2, fresh.promise);
		old.answer([]);
		await old.promise;
		expect(fetches.get('general', 2)).toBe(fresh.promise);

		fresh.answer(['hello']);
		await fresh.promise;
		expect(fetches.get('general', 2)).toBeUndefined();
	});
});
