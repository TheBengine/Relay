// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Draws one Rust-driven Relay flow (see state/FlowTypes.ts) with Fluxer's
// Modal, Input, RadioGroup, Checkbox-style Switch and Buttons.

import * as Modal from '@app/features/app/components/dialogs/Modal';
import {Button} from '@app/features/ui/button/Button';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import {useEffect, useRef, useState} from 'react';
import {Block, Field} from '../components/RelayBlocks';
import {FieldError, Note} from '../components/RelayControls';
import styles from '../components/RelaySettings.module.css';
import {RelayError, RelayHost} from '../host/RelayHost';
import {isPlace, openPlace} from '../screens/openPlace';
import {accountEntry, type AccountIntent} from '../state/AccountEntry';
import {firstTextField, submitWhenReady} from '../state/FlowSubmit';
import type {FlowEvent, FlowKind, FlowView} from '../state/FlowTypes';

export function FlowModal({
	kind,
	params,
	onDone,
	accountIntent,
}: {
	accountIntent?: AccountIntent;
	kind: FlowKind;
	params?: Record<string, unknown>;
	onDone?: (done: Record<string, unknown>) => void | Promise<boolean>;
}) {
	const [flowId, setFlowId] = useState<string | null>(null);
	const [view, setView] = useState<FlowView | null>(null);
	const [error, setError] = useState<RelayError | null>(null);
	const [pending, setPending] = useState<string | null>(null);
	const latest = useRef<FlowView | null>(null);
	const sending = useRef<Promise<unknown>>(Promise.resolve());

	useEffect(() => {
		let id: string | null = null;
		let live = true;
		const entry = accountEntry(kind === 'relay_account' ? accountIntent : undefined);
		const present = (screen: FlowView) => {
			latest.current = screen;
			setView(screen);
			if (!id) return;
			const action = entry.take(screen);
			if (!action) return;
			setPending(action);
			void RelayHost.call('flow.action', {flow_id: id, action})
				.catch((err: RelayError) => {
					entry.cancel();
					if (live) setError(err);
				})
				.finally(() => {
					if (live) setPending((current) => current === action ? null : current);
				});
		};
		const stop = RelayHost.subscribe('flow', (value) => {
			const event = value as FlowEvent;
			if (!live || event.flow_id !== id) return;
			if (event.view === null) {
				// A repeated completion must not sign in or navigate twice.
				live = false;
				ModalCommands.pop();
				if (!event.done) return;
				const place = event.done.open;
				const completed = onDone?.(event.done);
				if (isPlace(place)) {
					// The login page first establishes the session and opens Home.
					// In an existing session there is no login step to wait for.
					if (completed) void completed.then((ok) => { if (ok) openPlace(place); });
					else openPlace(place);
				}
			} else present(event.view);
		});
		RelayHost.call<{flow_id: string; view: FlowView}>('flow.open', {kind, params: params ?? {}})
			.then((opened) => {
				if (!live) {
					void RelayHost.call('flow.close', {flow_id: opened.flow_id}).catch(() => undefined);
					return;
				}
				id = opened.flow_id;
				setFlowId(opened.flow_id);
				present(opened.view);
			})
			.catch((e: RelayError) => live && setError(e));
		return () => {
			live = false;
			stop();
			if (id) void RelayHost.call('flow.close', {flow_id: id}).catch(() => undefined);
		};
	}, [kind, params, onDone, accountIntent]);

	const input = (field: string, value: string | boolean | number) => {
		if (!flowId) return;
		sending.current = RelayHost.call('flow.input', {flow_id: flowId, field, value}).catch(setError);
	};
	const act = async (action: string) => {
		if (!flowId) return;
		setPending(action);
		setError(null);
		try {
			await RelayHost.call('flow.action', {flow_id: flowId, action});
		} catch (e) {
			setError(e as RelayError);
		} finally {
			setPending(null);
		}
	};
	// Enter does what the dialog's main button does.
	const submit = () => {
		if (pending !== null) return;
		void sending.current.then(() => submitWhenReady(() => latest.current, (action) => void act(action)));
	};
	const focused = firstTextField(view);

	return (
		<Modal.Root size="medium" centered data-flx={`relay.flow.${kind}`}>
			<Modal.Header title={view?.title ?? ''} />
			<Modal.Content>
				<Modal.ContentLayout>
					<div className={styles.stack}>
						{view?.step && <Note>{view.step}</Note>}
						{view?.blocks.map((block, index) => <Block key={`${index}-${block.kind}`} block={block} />)}
						{view?.fields.map((field) => (
							<Field
								key={field.id}
								field={field}
								onInput={input}
								onEnter={submit}
								autoFocus={field.id === focused}
							/>
						))}
						<FieldError error={error} />
					</div>
				</Modal.ContentLayout>
			</Modal.Content>
			<Modal.Footer>
				{view?.actions.map((action) => (
					<Button
						key={action.id}
						variant={action.variant}
						disabled={!action.enabled || pending !== null}
						submitting={pending === action.id || action.busy}
						onClick={() => void act(action.id)}
						data-flx={`relay.flow.${kind}.${action.id}`}
					>
						{action.label}
					</Button>
				))}
			</Modal.Footer>
		</Modal.Root>
	);
}
