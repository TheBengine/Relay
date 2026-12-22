// SPDX-License-Identifier: AGPL-3.0-or-later

import {describe, expect, it} from 'vitest';
import {noteRefusal, withRelayReason} from './RelayReasons';

const REASON = 'Groups need your Relay account. Sign in to Friends first.';
const EMPTY = 'Something went wrong. Please try again in a moment.';

describe('withRelayReason', () => {
	it('shows why Relay refused, only just after it did', () => {
		noteRefusal('POST', 400, {code: 'BAD_REQUEST', message: REASON}, 1000);
		expect(withRelayReason(EMPTY, 1500)).toBe(REASON);
		expect(withRelayReason(EMPTY, 9000)).toBe(EMPTY);
		// A window that was open before keeps its text.
		expect(withRelayReason(EMPTY, 900)).toBe(EMPTY);
	});

	it('keeps a text that already says why', () => {
		noteRefusal('POST', 400, {code: 'BAD_REQUEST', message: REASON}, 1000);
		expect(withRelayReason('This group has too many people', 1000)).toBe('This group has too many people');
	});

	it('is not misled by what the page asks for on its own', () => {
		noteRefusal('POST', 400, {code: 'BAD_REQUEST', message: REASON}, 1000);
		noteRefusal('GET', 404, {code: 'X', message: 'Not there'}, 1100);
		noteRefusal('POST', 404, {code: 'UNKNOWN_ROUTE', message: 'Relay does not support POST /x'}, 1200);
		expect(withRelayReason(EMPTY, 1500)).toBe(REASON);
	});
});
