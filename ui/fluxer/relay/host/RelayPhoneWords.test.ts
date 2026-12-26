// SPDX-License-Identifier: AGPL-3.0-or-later

import {describe, expect, it} from 'vitest';
import {inPhoneWords, phoneMessages, phoneView, phoneWords} from './RelayPhoneWords';

describe('phone words', () => {
	it('names the phone where Relay means the device in hand', () => {
		expect(inPhoneWords('Remove from this PC')).toBe('Remove from this phone');
		expect(inPhoneWords("Uses more of this PC's processor.")).toBe("Uses more of this phone's processor.");
		expect(inPhoneWords('Sign in from other PCs.')).toBe('Sign in from other devices.');
		expect(inPhoneWords('On the original PC: paste the code from your new PC')).toBe(
			'On the original device: paste the code from your new device',
		);
		expect(inPhoneWords('the PC that hosts this server')).toBe('the PC that hosts this server');
	});

	it('changes nothing in the window on a PC', () => {
		const messages = {a: ['Remove from this PC']};
		expect(phoneWords('this PC')).toBe('this PC');
		expect(phoneMessages(messages)).toBe(messages);
	});

	it('leaves out what needs a PC and keeps what somebody typed', () => {
		const view = phoneView({
			title: 'Relay on this PC',
			fields: [{id: 'name', label: 'Name of this PC', value: 'this PC'}, {id: 'game_activity', label: 'Games'}],
			actions: [{id: 'host', label: 'Host a server on this PC'}, {id: 'join', label: 'Join'}],
			sections: [{id: 'relay-desktop-window', title: 'Window'}, {id: 'relay-this-pc', title: 'This PC', blocks: [], fields: [], actions: []}],
		});
		expect(view).toEqual({
			title: 'Relay on this phone',
			fields: [{id: 'name', label: 'Name of this phone', value: 'this PC'}],
			actions: [{id: 'join', label: 'Join'}],
			sections: [{id: 'relay-this-pc', title: 'This phone', blocks: [], fields: [], actions: []}],
		});
	});
});
