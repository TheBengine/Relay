// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Shapes of the `e2ee.*` and `protection.*` answers (crates/relay-client/src/relay_web/e2ee.rs).
// Only public information: names, device ids, security codes (fingerprints), safety numbers.

export type Tone = 'good' | 'bad' | 'muted';

export interface E2eeNotice {
	device_id: string;
	user_id: string;
	kind: 'code_changed' | 'new_own_device';
	title: string;
	body: string;
}

export interface E2eeStatus {
	connected: boolean;
	open_mode: boolean;
	heading: string;
	summary?: {
		kind: 'needs_attention' | 'unsupported' | 'not_ready' | 'no_other_devices' | 'needs_review' | 'protected';
		tone: Tone;
		title: string;
		description: string;
		people: number;
		verified: number;
		review: number;
		can_show_own_code: boolean;
	};
	problem?: string | null;
	detail?: string | null;
	own?: {device_id: string; security_code: string | null; card: string | null};
	notices?: Array<E2eeNotice>;
	history?: {
		archived_bytes: number;
		byte_limit: number;
		segments: number;
		segment_limit: number;
		records: number;
	} | null;
}

export interface E2eeDevice {
	index: number;
	device_id: string;
	security_code: string | null;
	label: string;
	tone: Tone;
	note: string | null;
	verified: boolean;
	needs_review: boolean;
	changed: boolean;
}

export interface E2eePerson {
	user_id: string;
	name: string;
	label: string;
	tone: Tone;
	needs_review: boolean;
	verified: boolean;
	action: 'Review' | 'Devices' | 'Verify';
	devices: Array<E2eeDevice>;
}

export interface E2eeOwnDevices {
	current_device_id: string;
	own: Array<{device_id: string; security_code: string | null; current: boolean; label: string}>;
	identities: Array<{name: string; index: number; user_id: string; device_id: string; security_code: string | null}>;
}

export interface ProtectionState {
	level: 'protected' | 'open';
	revision: number;
	standing: 'protected' | 'needs_decision' | 'accepted';
	owner: boolean;
	title: string;
	description: string;
}

/** `e2ee.verify.get`: one entry per device of the person. `rows` is null when no safety number can be made. */
export interface VerifyCode {
	user_id: string;
	name: string;
	devices: Array<{
		index: number;
		device_id: string;
		fingerprint: string;
		rows: [string, string, string] | null;
		verified: boolean;
		needs_review: boolean;
	}>;
}

/** Topic `e2ee.backup`: progress and result of creating or opening a history backup. */
export interface BackupEvent {
	pending: boolean;
	result?: {ok: boolean; message: string} | null;
	opened?: {created_at: string; records: number; server_id: string; user_id: string} | null;
}

export interface BackupPage {
	total: number;
	page: number;
	rows: Array<{sequence: number; content: string; attachments: Array<string>; author_id: string; scope: string}>;
}

/** Topic `e2ee.transfer`. The transfer code is shown once to be typed on the other PC; it is never stored by the page. */
export interface TransferState {
	available: boolean;
	unavailable_reason?: string | null;
	code?: string | null;
	pending: boolean;
	sending: boolean;
	result?: {ok: boolean; message: string} | null;
}

/** Security codes are shown in groups of eight, as in the egui page. */
export function groupCode(code: string | null): string {
	if (!code || code.length !== 64) return 'Security code unavailable';
	return code.match(/.{8}/g)!.join(' ');
}
