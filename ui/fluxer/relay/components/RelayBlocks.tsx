// SPDX-License-Identifier: AGPL-3.0-or-later
//
// The pieces Relay's Rust-described flows and panels are drawn with: text
// blocks, fields and action buttons, all made of Fluxer's own components.

import {Button} from '@app/features/ui/button/Button';
import * as TextCopyCommands from '@app/features/ui/commands/TextCopyCommands';
import {Input} from '@app/features/ui/components/form/FormInput';
import {Switch} from '@app/features/ui/components/form/FormSwitch';
import {QRCodeCanvas} from '@app/features/ui/components/QRCodeCanvas';
import {RadioGroup} from '@app/features/ui/radio_group/RadioGroup';
import {WarningAlert} from '@app/features/ui/warning_alert/WarningAlert';
import {useLingui} from '@lingui/react';
import {useEffect, useRef, useState} from 'react';
import type {FlowBlock, FlowField} from '../state/FlowTypes';
import {ChoiceRow, Note, SliderRow} from './RelayControls';
import styles from './RelaySettings.module.css';

/** Nobody reads an invitation of several hundred letters: one line shows what it is, and marking it copies the whole. */
const ONE_LINE = {whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis'} as const;
const isLongLink = (text: string): boolean => text.length > 120 && !/\s/.test(text);

export function Block({block}: {block: FlowBlock}) {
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
					<div className={styles.mono} style={isLongLink(block.text) ? ONE_LINE : undefined}>
						{block.text}
					</div>
					{block.copy && (
						<div className={styles.row}>
							<Button small variant="secondary" onClick={() => void TextCopyCommands.copy(i18n, block.copy ?? '')}>
								Copy
							</Button>
						</div>
					)}
				</div>
			);
		case 'qr':
			return (
				<div role="img" aria-label={block.label}>
					<QRCodeCanvas data={block.data} size={180} />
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

export function Field({
	field,
	onInput,
	onEnter,
	autoFocus = false,
}: {
	field: FlowField;
	onInput: (id: string, value: string | boolean | number) => void;
	/** Enter in a text field, after what was typed is sent. */
	onEnter?: () => void;
	autoFocus?: boolean;
}) {
	// Text is kept locally while typing and sent quickly (and flushed on blur);
	// passwords are sent once and not kept by Rust's view.
	const initial = field.kind === 'text' || field.kind === 'password' ? field.value : '';
	const [text, setText] = useState(initial);
	const focused = useRef(false);
	const pending = useRef<string | null>(null);
	const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

	useEffect(() => {
		if (field.kind === 'text' && !focused.current) {
			setText(field.value);
		}
	}, [field.id, field.kind, field.value]);

	useEffect(() => {
		return () => {
			if (timer.current) {
				clearTimeout(timer.current);
				timer.current = null;
			}
		};
	}, []);

	const flush = () => {
		if (timer.current) {
			clearTimeout(timer.current);
			timer.current = null;
		}
		if (pending.current !== null) {
			const value = pending.current;
			pending.current = null;
			onInput(field.id, value);
		}
	};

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
	if (field.kind === 'number') {
		return (
			<SliderRow
				id={field.id}
				label={field.label}
				value={field.value}
				min={field.min}
				max={field.max}
				step={field.step}
				unit={field.unit ?? ''}
				factoryDefault={field.default ?? field.value}
				disabled={field.disabled}
				onChange={(value) => onInput(field.id, value)}
			/>
		);
	}
	if (field.kind === 'select') {
		return (
			<ChoiceRow
				id={field.id}
				label={field.label}
				value={field.value}
				options={field.options.map((o) => ({value: o.value, label: o.label}))}
				onChange={(value) => onInput(field.id, value)}
			/>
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
			autoFocus={autoFocus}
			onKeyDown={(event) => {
				if (event.key !== 'Enter' || event.nativeEvent.isComposing || !onEnter) return;
				event.preventDefault();
				flush();
				onEnter();
			}}
			onFocus={() => {
				focused.current = true;
			}}
			onBlur={() => {
				focused.current = false;
				flush();
			}}
			onChange={(event) => {
				const value = event.target.value;
				setText(value);
				pending.current = value;
				if (timer.current) clearTimeout(timer.current);
				timer.current = setTimeout(flush, 60);
			}}
		/>
	);
}
