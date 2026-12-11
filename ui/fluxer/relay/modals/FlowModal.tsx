// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Draws one Rust-driven Relay flow (see state/FlowTypes.ts) with Fluxer's
// Modal, Input, RadioGroup, Checkbox-style Switch and Buttons.

import * as Modal from '@app/features/app/components/dialogs/Modal';
import {Button} from '@app/features/ui/button/Button';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import * as TextCopyCommands from '@app/features/ui/commands/TextCopyCommands';
import {Input} from '@app/features/ui/components/form/FormInput';
import {Switch} from '@app/features/ui/components/form/FormSwitch';
import {RadioGroup} from '@app/features/ui/radio_group/RadioGroup';
import {WarningAlert} from '@app/features/ui/warning_alert/WarningAlert';
import {useLingui} from '@lingui/react';
import {useEffect, useRef, useState} from 'react';
import {FieldError, Note} from '../components/RelayControls';
import styles from '../components/RelaySettings.module.css';
import {RelayError, RelayHost} from '../host/RelayHost';
import type {FlowBlock, FlowEvent, FlowField, FlowKind, FlowView} from '../state/FlowTypes';

function Block({block}: {block: FlowBlock}) {
	const {i18n} = useLingui();
	switch (block.kind) {
		case 'text':
			return <span>{block.text}</span>;
		case 'note':
			return <Note>{block.text}</Note>;
		case 'success':
			return <p className={styles.badgeGood}>{block.text}</p>;
		case 'error':
			return (
				<p className={styles.fieldError} role="alert">
					{block.text}
				</p>
			);
		case 'warning':
			return <WarningAlert title={block.title}>{block.text}</WarningAlert>;
		case 'status':
			return <Note>{block.busy ? `${block.text}…`.replace(/……$/, '…') : block.text}</Note>;
		case 'code':
			return (
				<div className={styles.card}>
					<div className={styles.mono}>{block.text}</div>
					{block.copy && (
						<div className={styles.row}>
							<Button small variant="secondary" onClick={() => void TextCopyCommands.copy(i18n, block.copy ?? '')}>
								Copy
							</Button>
						</div>
					)}
				</div>
			);
		case 'progress':
			return (
				<div className={styles.stack}>
					<div className={styles.meter}>
						<div className={styles.meterFill} style={{width: `${Math.round(block.value * 100)}%`}} />
					</div>
					<Note>{block.text}</Note>
				</div>
			);
		case 'link':
			return (
				<a href={block.url} target="_blank" rel="noreferrer">
					{block.text}
				</a>
			);
	}
}

function Field({field, onInput}: {field: FlowField; onInput: (id: string, value: string | boolean) => void}) {
	// Text is kept locally while typing and sent after a short pause; passwords are sent once and not kept by Rust's view.
	const [text, setText] = useState(field.kind === 'text' || field.kind === 'password' ? field.value : '');
	const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
	if (field.kind === 'choice') {
		return (
			<div className={styles.stack}>
				<span className={styles.listRowTitle}>{field.label}</span>
				<RadioGroup
					options={field.options.map((o) => ({value: o.value, name: o.label, desc: o.description, disabled: o.disabled}))}
					value={field.value}
					onChange={(value) => onInput(field.id, value)}
				/>
				{field.error && <p className={styles.fieldError}>{field.error}</p>}
			</div>
		);
	}
	if (field.kind === 'check') {
		return (
			<Switch
				label={field.label}
				description={field.description}
				value={field.value}
				onChange={(value) => onInput(field.id, value)}
			/>
		);
	}
	return (
		<Input
			type={field.kind === 'password' ? 'password' : 'text'}
			label={field.label}
			placeholder={field.placeholder}
			maxLength={field.max ?? 1024}
			value={text}
			error={field.error ?? undefined}
			autoComplete="off"
			spellCheck={false}
			onChange={(event) => {
				const value = event.target.value;
				setText(value);
				if (timer.current) clearTimeout(timer.current);
				timer.current = setTimeout(() => onInput(field.id, value), 200);
			}}
		/>
	);
}

export function FlowModal({kind, params}: {kind: FlowKind; params?: Record<string, unknown>}) {
	const [flowId, setFlowId] = useState<string | null>(null);
	const [view, setView] = useState<FlowView | null>(null);
	const [error, setError] = useState<RelayError | null>(null);
	const [pending, setPending] = useState<string | null>(null);

	useEffect(() => {
		let id: string | null = null;
		let live = true;
		const stop = RelayHost.subscribe('flow', (value) => {
			const event = value as FlowEvent;
			if (!live || event.flow_id !== id) return;
			if (event.view === null) ModalCommands.pop();
			else setView(event.view);
		});
		RelayHost.call<{flow_id: string; view: FlowView}>('flow.open', {kind, params: params ?? {}})
			.then((opened) => {
				if (!live) return;
				id = opened.flow_id;
				setFlowId(opened.flow_id);
				setView(opened.view);
			})
			.catch((e: RelayError) => live && setError(e));
		return () => {
			live = false;
			stop();
			if (id) void RelayHost.call('flow.close', {flow_id: id}).catch(() => undefined);
		};
	}, [kind, params]);

	const input = (field: string, value: string | boolean) => {
		if (!flowId) return;
		void RelayHost.call('flow.input', {flow_id: flowId, field, value}).catch(setError);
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

	return (
		<Modal.Root size="medium" centered data-flx={`relay.flow.${kind}`}>
			<Modal.Header title={view?.title ?? ''} />
			<Modal.Content>
				<Modal.ContentLayout>
					<div className={styles.stack}>
						{view?.step && <Note>{view.step}</Note>}
						{view?.blocks.map((block, index) => <Block key={`${index}-${block.kind}`} block={block} />)}
						{view?.fields.map((field) => <Field key={field.id} field={field} onInput={input} />)}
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
