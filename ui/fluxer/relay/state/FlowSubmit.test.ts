// SPDX-License-Identifier: AGPL-3.0-or-later

import {describe, expect, test} from 'vitest';
import {firstTextField, submitWhenReady} from './FlowSubmit';
import type {FlowView} from './FlowTypes';

function view(enabled: boolean, busy = false): FlowView {
	return {
		title: 'Sign in',
		blocks: [],
		fields: [
			{id: 'keep', kind: 'check', label: 'Keep me signed in', value: true},
			{id: 'name', kind: 'text', label: 'Name', value: ''},
			{id: 'password', kind: 'password', label: 'Password', value: ''},
		],
		actions: [
			{id: 'back', label: 'Back', variant: 'secondary', enabled: true, busy: false},
			{id: 'sign_in', label: 'Sign in', variant: 'primary', enabled, busy},
		],
	} as unknown as FlowView;
}

describe('Enter in a Relay dialog', () => {
	test('starts in the first text field', () => {
		expect(firstTextField(view(true))).toBe('name');
		expect(firstTextField(null)).toBeNull();
	});

	test('waits until Relay has seen what was typed', async () => {
		let now = view(false);
		const ran: Array<string> = [];
		let waits = 0;
		const done = await submitWhenReady(
			() => now,
			(action) => ran.push(action),
			async () => {
				if (++waits === 2) now = view(true);
			},
		);
		expect(done).toBe(true);
		expect(ran).toEqual(['sign_in']);
	});

	test('does nothing while the button stays closed or is already working', async () => {
		const ran: Array<string> = [];
		const run = (action: string) => ran.push(action);
		expect(await submitWhenReady(() => view(false), run, async () => undefined)).toBe(false);
		expect(await submitWhenReady(() => view(true, true), run, async () => undefined)).toBe(false);
		expect(ran).toEqual([]);
	});
});
