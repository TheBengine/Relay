// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Small building blocks for Relay-only settings, made only from Fluxer's own
// components (Slider, CompactComboboxRow, RadioGroup) so every Relay page
// looks like the rest of Fluxer's settings.

import {Slider} from '@app/features/ui/components/Slider';
import {canResetSliderValue, SliderResetIconButton} from '@app/features/ui/components/slider/SliderResetIconButton';
import {CompactComboboxRow} from '@app/features/user/components/modals/tabs/components/CompactComboboxRow';
import {observer} from 'mobx-react-lite';
import type React from 'react';
import type {RelayError} from '../host/RelayHost';
import styles from './RelaySettings.module.css';

export function formatNumber(value: number, unit: string): string {
	const digits = Math.abs(value) >= 100 || Number.isInteger(value) ? 0 : 1;
	const text = value.toFixed(digits);
	if (unit === ':1') return `${text}:1`;
	if (unit === '%') return `${text} %`;
	return unit ? `${text} ${unit}` : text;
}

interface SliderRowProps {
	id: string;
	label: React.ReactNode;
	description?: React.ReactNode;
	value: number;
	min: number;
	max: number;
	step?: number;
	unit?: string;
	/** The value "reset" goes back to. */
	factoryDefault: number;
	/** Shown values may be scaled, for example gain 1.5 shown as 150 %. */
	scale?: number;
	disabled?: boolean;
	onChange: (value: number) => void;
}

/** A labelled slider that sends its value when the pointer is released. */
export const SliderRow = observer(
	({id, label, description, value, min, max, step, unit = '', factoryDefault, scale = 1, disabled, onChange}: SliderRowProps) => {
		const shown = value * scale;
		const send = (next: number) => onChange(next / scale);
		return (
			<div className={styles.sliderBlock} data-flx={`relay.slider.${id}`}>
				<div className={styles.sliderLabelRow}>
					<div className={styles.sliderLabel}>{label}</div>
					<SliderResetIconButton
						canReset={canResetSliderValue(shown, factoryDefault * scale, disabled)}
						onReset={() => onChange(factoryDefault)}
						ariaLabel="Reset to default"
						dataFlx={`relay.slider.${id}.reset`}
					/>
				</div>
				<Slider
					value={shown}
					defaultValue={shown}
					factoryDefaultValue={factoryDefault * scale}
					minValue={min * scale}
					maxValue={max * scale}
					step={step ?? (max * scale - min * scale > 50 ? 1 : 0.1)}
					disabled={disabled}
					onValueRender={(v) => formatNumber(v, unit)}
					onValueChange={send}
					ariaLabel={typeof label === 'string' ? label : undefined}
					data-flx={`relay.slider.${id}.control`}
				/>
				{description && <p className={styles.note}>{description}</p>}
			</div>
		);
	},
);

interface ChoiceRowProps<V extends string | number> {
	id: string;
	label: React.ReactNode;
	description?: React.ReactNode;
	value: V;
	options: ReadonlyArray<{value: V; label: string}>;
	disabled?: boolean;
	onChange: (value: V) => void;
}

export function ChoiceRow<V extends string | number>({id, label, description, value, options, disabled, onChange}: ChoiceRowProps<V>) {
	return (
		<CompactComboboxRow<V>
			label={label}
			description={description}
			value={value}
			options={options}
			disabled={disabled}
			onChange={onChange}
			controlWidth="wide"
			menuMinWidth={280}
			dataFlx={`relay.choice.${id}`}
		/>
	);
}

export const Note: React.FC<{children: React.ReactNode}> = ({children}) => <p className={styles.note}>{children}</p>;

/** The refusal from Rust for one field, under the control that sent it. */
export const FieldError = observer(({error, field}: {error: RelayError | null; field?: string}) => {
	if (!error) return null;
	if (field && error.field && !error.field.startsWith(field)) return null;
	return (
		<p className={styles.fieldError} role="alert">
			{error.message}
		</p>
	);
});

/** A level bar with an optional marker (the voice-activity threshold). */
export const LevelMeter = observer(({level, marker}: {level: number; marker?: number | null}) => {
	const pct = (v: number) => `${Math.max(0, Math.min(1, v)) * 100}%`;
	return (
		<div className={styles.meter} role="meter" aria-valuemin={0} aria-valuemax={1} aria-valuenow={level}>
			<div className={styles.meterFill} style={{width: pct(level)}} />
			{marker != null && <div className={styles.meterMarker} style={{left: pct(marker)}} />}
		</div>
	);
});
