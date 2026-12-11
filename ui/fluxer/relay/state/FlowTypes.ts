// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Multi-step Relay flows (joining with an invitation, hosting a server,
// moving a community, signing in to the Relay account, inviting someone)
// are state machines in Rust, the same ones the egui dialogs drive. Rust
// describes the current step as a FlowView; the page only draws it with
// Fluxer's components and sends field input and button presses back. So a
// step, a warning or a refusal can never be lost in translation.
//
// Methods: flow.open {kind, params} -> {flow_id, view}; flow.input {flow_id,
// field, value}; flow.action {flow_id, action}; flow.close {flow_id}.
// Topic `flow` pushes {flow_id, view} on every change; view null = finished.

export type FlowKind = 'join' | 'invite' | 'host_setup' | 'handover' | 'relay_account' | 'password_reset';

export type FlowBlock =
	| {kind: 'text' | 'note' | 'success' | 'error'; text: string}
	| {kind: 'warning'; title: string; text: string}
	| {kind: 'status'; text: string; busy: boolean}
	| {kind: 'code'; text: string; copy?: string | null}
	| {kind: 'progress'; value: number; text: string}
	| {kind: 'link'; text: string; url: string};

export type FlowField =
	| {kind: 'text' | 'password'; id: string; label: string; value: string; placeholder?: string; max?: number; error?: string | null}
	| {kind: 'choice'; id: string; label: string; value: string; options: Array<{value: string; label: string; description?: string; disabled?: boolean}>; error?: string | null}
	| {kind: 'check'; id: string; label: string; description?: string; value: boolean};

export interface FlowAction {
	id: string;
	label: string;
	variant: 'primary' | 'secondary' | 'danger';
	enabled: boolean;
	/** The action runs a Windows prompt or check that takes a while. */
	busy?: boolean;
}

export interface FlowView {
	title: string;
	/** Step label, for example "Step 2 of 4". */
	step?: string | null;
	blocks: Array<FlowBlock>;
	fields: Array<FlowField>;
	actions: Array<FlowAction>;
	/** Closing asks first when the flow would lose work (for example during a handover). */
	confirm_close?: string | null;
}

export interface FlowEvent {
	flow_id: string;
	view: FlowView | null;
}
