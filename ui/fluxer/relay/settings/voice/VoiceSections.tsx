// SPDX-License-Identifier: AGPL-3.0-or-later
//
// The sections of Relay's Voice & video settings (inventory rows R13-R35).
// Wording comes from Rust (`audio.catalog`) where it describes a choice, so
// the egui page and this page say the same thing. Every control edits the
// draft; Fluxer's own "unsaved changes" banner saves it.

import {SettingsSection} from '@app/features/app/components/dialogs/shared/SettingsSection';
import {Button} from '@app/features/ui/button/Button';
import {Switch} from '@app/features/ui/components/form/FormSwitch';
import {RadioGroup} from '@app/features/ui/radio_group/RadioGroup';
import {WarningAlert} from '@app/features/ui/warning_alert/WarningAlert';
import {Trans} from '@lingui/react/macro';
import {observer} from 'mobx-react-lite';
import type React from 'react';
import {useEffect, useState} from 'react';
import {ChoiceRow, FieldError, formatNumber, LevelMeter, Note, SliderRow} from '../../components/RelayControls';
import styles from '../../components/RelaySettings.module.css';
import {onPhone} from '../../host/RelayPhone';
import {phoneWords} from '../../host/RelayPhoneWords';
import {RelayHost} from '../../host/RelayHost';
import {savedDeviceId} from '../../voice/RelayDevices';
import type {AudioCatalog, AudioPatch, AudioSettings, AudioSnapshot, VoiceChainSettings} from '../../state/AudioTypes';
import RelayAudio from '../../state/RelayAudioSettings';

interface SectionProps {
	snapshot: AudioSnapshot;
	catalog: AudioCatalog;
}

type SettingsPatch = NonNullable<AudioPatch['settings']>;

function set(settings: SettingsPatch): void {
	void RelayAudio.patch({settings});
}

function defaultOf<K extends keyof AudioSettings>(catalog: AudioCatalog, key: K): number {
	return Number(catalog.defaults[key] ?? 0);
}

/** R23: the estimate the egui page pins at the top of Voice & video. */
export const DelayBar = observer(({snapshot}: {snapshot: AudioSnapshot}) => {
	const {delay} = snapshot;
	const route = RelayAudio.route;
	return (
		<div className={styles.delayBar} data-flx="relay.voice.delay-bar">
			<div className={styles.delayTotal}>
				<Trans>Expected voice delay: {delay.label}</Trans>
			</div>
			<div className={styles.delayParts}>
				{delay.parts.map((part) => (
					<span key={part.name}>
						{part.name}:{' '}
						{part.ms != null
							? formatNumber(part.ms, 'ms')
							: part.min_ms === part.max_ms
								? formatNumber(part.min_ms ?? 0, 'ms')
								: `${part.min_ms}–${part.max_ms} ms`}
					</span>
				))}
			</div>
			{route && (
				<Note>
					<Trans>
						Measured voice round trip on the active route: {formatNumber(route.rtt_ms, 'ms')}. Shown separately, not
						added to the one-way estimate.
					</Trans>
				</Note>
			)}
		</div>
	);
});

interface DeviceList {
	inputs: Array<{name: string; label?: string; bluetooth?: boolean}>;
	outputs: Array<{name: string; label?: string; bluetooth?: boolean}>;
}

/** R13, R29, R30, R31: devices, volumes, Listen to Myself and guided setup. */
export const InputOutputSection = observer(({snapshot, catalog}: SectionProps) => {
	const draft = snapshot.draft;
	const [devices, setDevices] = useState<DeviceList | null>(null);
	useEffect(() => {
		// The device list belongs to the voice stream (`devices.*`).
		let revision = 0;
		const refresh = () => {
			const request = ++revision;
			RelayHost.call<DeviceList>('devices.list').then(
				(list) => { if (request === revision) setDevices(list); },
				() => { if (request === revision) setDevices(null); },
			);
		};
		const unsubscribe = RelayHost.subscribe('devices', (value) => {
			++revision;
			setDevices(value as DeviceList);
		});
		refresh();
		window.addEventListener('focus', refresh);
		navigator.mediaDevices?.addEventListener?.('devicechange', refresh);
		return () => {
			++revision;
			unsubscribe();
			window.removeEventListener('focus', refresh);
			navigator.mediaDevices?.removeEventListener?.('devicechange', refresh);
		};
	}, []);
	const chosen = (list: DeviceList['inputs'] | undefined, saved: string | null) =>
		saved ? savedDeviceId((list ?? []).map((d) => ({id: d.name, label: d.label ?? d.name})), saved) : null;
	const input = chosen(devices?.inputs, draft.input_device);
	const output = chosen(devices?.outputs, draft.output_device);
	const deviceOptions = (list: DeviceList['inputs'] | undefined, saved: string | null) => {
		const options = [{value: '', label: phoneWords('Windows default')}];
		for (const device of list ?? []) options.push({value: device.name, label: device.label ?? device.name});
		if (saved && !options.some((o) => o.value === saved)) {
			const legacy = options.some((o) => o.label === saved);
			const label = saved.startsWith('wasapi:') ? 'Selected device (not connected)' : legacy ? saved : `${saved} (not connected)`;
			options.push({value: saved, label});
		}
		return options;
	};
	const bluetoothOutput = devices?.outputs.find((d) => d.name === output)?.bluetooth;
	return (
		<SettingsSection id="audio" title={<Trans>Input and output</Trans>} data-flx="relay.voice.input-output">
			<ChoiceRow<string>
				id="input-device"
				label={<Trans>Input device</Trans>}
				value={input ?? ''}
				options={deviceOptions(devices?.inputs, input)}
				onChange={(value) => set({input_device: value || null})}
			/>
			<ChoiceRow<string>
				id="output-device"
				label={<Trans>Output device</Trans>}
				value={output ?? ''}
				options={deviceOptions(devices?.outputs, output)}
				onChange={(value) => set({output_device: value || null})}
			/>
			<Note><Trans>Only Windows default follows system changes. A selected device stays selected and pauses while disconnected.</Trans></Note>
			{bluetoothOutput && (
				<WarningAlert title={<Trans>Bluetooth headset</Trans>}>
					<Trans>
						Bluetooth headsets switch to a low-quality mode while their microphone is in use, and add delay. A wired
						headset or a separate microphone sounds better in calls.
					</Trans>
				</WarningAlert>
			)}
			<SliderRow
				id="input-volume"
				label={<Trans>Input volume</Trans>}
				value={draft.microphone_gain}
				min={catalog.limits.microphone_gain[0]}
				max={catalog.limits.microphone_gain[1]}
				factoryDefault={defaultOf(catalog, 'microphone_gain')}
				scale={100}
				step={1}
				unit="%"
				onChange={(value) => set({microphone_gain: value})}
			/>
			<SliderRow
				id="output-volume"
				label={<Trans>Output volume</Trans>}
				value={draft.playback_volume}
				min={catalog.limits.playback_volume[0]}
				max={catalog.limits.playback_volume[1]}
				factoryDefault={defaultOf(catalog, 'playback_volume')}
				scale={100}
				step={1}
				unit="%"
				onChange={(value) => set({playback_volume: value})}
			/>
			<div className={styles.card} data-flx="relay.voice.listen">
				<div className={styles.cardHeader}>
					<div className={styles.cardTitle}>
						<Trans>Listen to Myself</Trans>
					</div>
					<Button
						variant={RelayAudio.listening ? 'secondary' : 'primary'}
						small
						onClick={() => (RelayAudio.listening ? RelayAudio.stopListen() : RelayAudio.startListen())}
						data-flx="relay.voice.listen.toggle"
					>
						{RelayAudio.listening ? <Trans>Stop Listening</Trans> : <Trans>Listen to Myself</Trans>}
					</Button>
				</div>
				<Note>
					<Trans>
						Hear your microphone through the same processing as a call, on your selected output device. Only you hear
						this; nothing is sent or saved. Use headphones to avoid feedback. Changes below are heard immediately; Save
						changes applies them to calls.
					</Trans>
				</Note>
				{RelayAudio.listening && RelayAudio.meter && (
					<LevelMeter level={RelayAudio.meter.level} marker={RelayAudio.meter.open_level} />
				)}
				<FieldError error={RelayAudio.error} field="listen" />
			</div>
			<Button
				variant="secondary"
				small
				onClick={() => void import('../../screens').then((screens) => screens.RelayScreens.openSoundSetup())}
				data-flx="relay.voice.guided-setup"
			>
				<Trans>Guided sound setup</Trans>
			</Button>
		</SettingsSection>
	);
});

/** R14-R16: input mode, push-to-talk, sensitivity and the voice-activity gate. */
export const InputModeSection = observer(({snapshot, catalog}: SectionProps) => {
	const draft = snapshot.draft;
	const automatic = snapshot.choices.automatic_sensitivity;
	const [pttKey, setPttKey] = useState<string | null>(null);
	const [recording, setRecording] = useState(false);
	useEffect(() => {
		RelayHost.call<{label: string}>('audio.ptt_key.get').then(
			(key) => setPttKey(key.label),
			() => setPttKey(null),
		);
	}, []);
	useEffect(() => {
		if (!recording) return;
		const onKey = (event: KeyboardEvent) => {
			event.preventDefault();
			setRecording(false);
			RelayHost.call<{label: string}>('audio.ptt_key.set', {code: event.code}).then(
				(key) => setPttKey(key.label),
				() => undefined,
			);
		};
		window.addEventListener('keydown', onKey, {once: true, capture: true});
		return () => window.removeEventListener('keydown', onKey, {capture: true});
	}, [recording]);
	return (
		<SettingsSection id="relay-input-mode" title={<Trans>Input mode</Trans>} data-flx="relay.voice.input-mode">
			<RadioGroup
				options={catalog.transmission.filter((o) => !onPhone || o.value !== 'push_to_talk').map((o) => ({value: o.value, name: o.label, desc: o.description}))}
				value={draft.transmission}
				onChange={(value) => set({transmission: value})}
				data-flx="relay.voice.input-mode.radio"
			/>
			{draft.transmission === 'push_to_talk' && (
				<div className={styles.stack}>
					<div className={styles.row}>
						<span className={styles.sliderLabel}>
							<Trans>Push-to-talk key</Trans>: {pttKey ?? '—'}
						</span>
						<Button variant="secondary" small onClick={() => setRecording(true)} data-flx="relay.voice.ptt.record">
							{recording ? <Trans>Press a key…</Trans> : <Trans>Change key</Trans>}
						</Button>
					</div>
					<Note>
						<Trans>The key works while Relay is in the background, also in games.</Trans>
					</Note>
					<SliderRow
						id="ptt-release"
						label={<Trans>Release delay</Trans>}
						description={<Trans>Keeps the microphone open this long after you let go, so your last word is not cut off.</Trans>}
						value={draft.push_to_talk_release_ms}
						min={catalog.limits.push_to_talk_release_ms[0]}
						max={catalog.limits.push_to_talk_release_ms[1]}
						step={10}
						unit="ms"
						factoryDefault={defaultOf(catalog, 'push_to_talk_release_ms')}
						onChange={(value) => set({push_to_talk_release_ms: Math.round(value)})}
					/>
				</div>
			)}
			{draft.transmission === 'voice_activation' && (
				<div className={styles.stack}>
					<Switch
						label={<Trans>Automatically determine input sensitivity</Trans>}
						value={automatic}
						onChange={(value) => void RelayAudio.patch({choices: {automatic_sensitivity: value}})}
						data-flx="relay.voice.sensitivity.automatic"
					/>
					{RelayAudio.meter && <LevelMeter level={RelayAudio.meter.level} marker={RelayAudio.meter.open_level} />}
					{!automatic && (
						<SliderRow
							id="threshold"
							label={<Trans>Input sensitivity</Trans>}
							description={<Trans>Your speech must cross this level before others hear you.</Trans>}
							value={draft.activation_threshold}
							min={catalog.limits.activation_threshold[0]}
							max={catalog.limits.activation_threshold[1]}
							scale={100}
							step={0.1}
							unit="%"
							factoryDefault={defaultOf(catalog, 'activation_threshold')}
							onChange={(value) => set({activation_threshold: value})}
						/>
					)}
				</div>
			)}
			{draft.transmission === 'voice_activation' && (
				<SettingsSection
					id="relay-voice-gate"
					title={<Trans>Voice activity timing</Trans>}
					description={<Trans>How quickly your microphone opens and closes around speech.</Trans>}
					isAdvanced
					data-flx="relay.voice.gate"
				>
					<SliderRow
						id="hold"
						label={<Trans>Hold</Trans>}
						description={<Trans>How long the microphone stays open after you stop speaking.</Trans>}
						value={draft.activation_hold_ms}
						min={catalog.limits.activation_hold_ms[0]}
						max={catalog.limits.activation_hold_ms[1]}
						step={10}
						unit="ms"
						factoryDefault={defaultOf(catalog, 'activation_hold_ms')}
						onChange={(value) => set({activation_hold_ms: Math.round(value)})}
					/>
					<SliderRow
						id="attack"
						label={<Trans>Fade in</Trans>}
						value={draft.activation_attack_ms}
						min={catalog.limits.activation_attack_ms[0]}
						max={catalog.limits.activation_attack_ms[1]}
						step={1}
						unit="ms"
						factoryDefault={defaultOf(catalog, 'activation_attack_ms')}
						onChange={(value) => set({activation_attack_ms: Math.round(value)})}
					/>
					<SliderRow
						id="release"
						label={<Trans>Fade out</Trans>}
						value={draft.activation_release_ms}
						min={catalog.limits.activation_release_ms[0]}
						max={catalog.limits.activation_release_ms[1]}
						step={5}
						unit="ms"
						factoryDefault={defaultOf(catalog, 'activation_release_ms')}
						onChange={(value) => set({activation_release_ms: Math.round(value)})}
					/>
				</SettingsSection>
			)}
		</SettingsSection>
	);
});

/** R17-R21: noise suppression and its models, keep the beginning of words, volume, echo. */
export const ProcessingSection = observer(({snapshot, catalog}: SectionProps) => {
	const draft = snapshot.draft;
	const noise = snapshot.choices.noise;
	const simple = catalog.noise.simple.some((o) => o.value === noise) ? noise : null;
	const model = catalog.noise.models.find((m) => m.value === noise);
	const removed = draft.removed_noise_model
		? catalog.noise.models.find((m) => m.value === draft.removed_noise_model)?.label ?? draft.removed_noise_model
		: null;
	return (
		<SettingsSection
			id="relay-processing"
			title={<Trans>Voice processing</Trans>}
			description={<Trans>Clean up background noise and speaker echo.</Trans>}
			data-flx="relay.voice.processing"
		>
			<div className={styles.stack}>
				<Button small variant="secondary" disabled={RelayAudio.busy}
					onClick={() => void RelayAudio.patch({choices: {headset_natural: true}})}
					data-flx="relay.voice.headset-natural">
					<Trans>Natural voice for headphones</Trans>
				</Button>
				<Note>
					<Trans>For a quiet room. Turns off noise suppression and echo cancellation, uses light compression, automatic packets and 128 kbps. Use headphones to avoid echo. Save to apply.</Trans>
				</Note>
			</div>
			<RadioGroup
				options={catalog.noise.simple.map((o) => ({value: o.value, name: o.label, desc: o.description}))}
				value={simple}
				onChange={(value) => void RelayAudio.patch({choices: {noise: value}})}
				data-flx="relay.voice.noise.radio"
			/>
			{removed && noise === 'enhanced' && (
				<Note>
					<Trans>{removed} is no longer included in Relay, so your saved choice now uses Enhanced.</Trans>
				</Note>
			)}
			{noise === 'enhanced' && (
				<ChoiceRow<string>
					id="noise-strength"
					label={<Trans>Enhanced strength</Trans>}
					description={catalog.noise_strength.find((s) => s.value === draft.noise_strength)?.description}
					value={draft.noise_strength}
					options={catalog.noise_strength}
					onChange={(value) => set({noise_strength: value})}
				/>
			)}
			<SettingsSection
				id="relay-compare-models"
				title={<Trans>Compare voice models</Trans>}
				description={catalog.noise.compare_help}
				isAdvanced
				defaultExpanded={simple === null}
				data-flx="relay.voice.compare-models"
			>
				<ChoiceRow<string>
					id="noise-model"
					label={<Trans>Voice model</Trans>}
					value={noise}
					options={[
						{value: 'none', label: 'None · No noise filter'},
						...catalog.noise.models.map((m) => ({value: m.value, label: `${m.label} · ~${m.delay_ms} ms`})),
					]}
					onChange={(value) => void RelayAudio.patch({choices: {noise: value}})}
				/>
				{model && (
					<>
						<Note>{model.description}</Note>
						<Note>
							<Trans>
								Estimated added filter delay: {model.delay_ms} ms. Includes model buffering and worker handoff; your
								audio devices add more delay.
							</Trans>
						</Note>
					</>
				)}
				<Note>{catalog.noise.fairness_help}</Note>
			</SettingsSection>
			<Switch
				label={<Trans>Keep the beginning of words</Trans>}
				description={
					<Trans>
						Voice Activity includes the preceding 10 ms so quiet word beginnings are not cut off (20 ms with 20 ms
						packets). Adds that much speech delay; never records a push-to-talk lead-in.
					</Trans>
				}
				value={draft.preserve_speech_start}
				onChange={(value) => set({preserve_speech_start: value})}
				data-flx="relay.voice.preserve-speech-start"
			/>
			<Switch
				label={<Trans>Keep microphone volume even</Trans>}
				description={<Trans>Boost quieter speech automatically and limit loud peaks.</Trans>}
				value={draft.automatic_microphone_volume}
				onChange={(value) => set({automatic_microphone_volume: value})}
				data-flx="relay.voice.auto-volume"
			/>
			{draft.automatic_microphone_volume && (
				<ChoiceRow<string>
					id="auto-volume-model"
					label={<Trans>Volume model</Trans>}
					description={catalog.automatic_volume_models.find((m) => m.value === draft.automatic_volume_model)?.description}
					value={draft.automatic_volume_model}
					options={catalog.automatic_volume_models}
					onChange={(value) => set({automatic_volume_model: value})}
				/>
			)}
			<Switch
				label={<Trans>Echo cancellation</Trans>}
				description={
					<Trans>Reduce speaker echo. Relay adapts automatically; headphones usually need no correction.</Trans>
				}
				value={draft.echo_cancellation}
				onChange={(value) => set({echo_cancellation: value})}
				data-flx="relay.voice.echo"
			/>
			<Switch
				label={<Trans>Compare speech detection</Trans>}
				description={
					<Trans>
						Show Silero's speech estimate during a call or microphone test. It does not change your sound or decide when
						you transmit.
					</Trans>
				}
				value={draft.compare_silero_vad}
				onChange={(value) => set({compare_silero_vad: value})}
				data-flx="relay.voice.silero"
			/>
			<FieldError error={RelayAudio.error} field="choices.noise" />
		</SettingsSection>
	);
});

/** R22: the voice chain with presets and one card per stage. */
export const VoiceChainSection = observer(({snapshot, catalog}: SectionProps) => {
	const chain = snapshot.draft.voice_chain;
	const preset = snapshot.choices.chain_preset;
	return (
		<SettingsSection
			id="relay-voice-chain"
			title={<Trans>Voice chain</Trans>}
			description={
				<Trans>
					Polish how you sound, like a streaming setup. Every stage works instantly, so it adds no delay.
				</Trans>
			}
			data-flx="relay.voice.chain"
		>
			<RadioGroup
				options={catalog.chain_presets.map((o) => ({value: o.value, name: o.label, desc: o.description}))}
				value={preset === 'custom' ? null : preset}
				onChange={(value) => void RelayAudio.choosePreset(value)}
				data-flx="relay.voice.chain.presets"
			/>
			{preset === 'custom' && (
				<Note>
					<Trans>Custom: you changed a preset. Pick one above to start again from it.</Trans>
				</Note>
			)}
			{!RelayAudio.meter && (
				<Note>
					<Trans>Start Listen to Myself or join a call to see each stage working.</Trans>
				</Note>
			)}
			{catalog.chain_stages.map((stage) => {
				const on = Boolean(chain[stage.switch]);
				const reduction = RelayAudio.chainMeters[stage.id] ?? 0;
				return (
					<div key={stage.id} className={styles.card} data-flx={`relay.voice.chain.${stage.id}`}>
						<Switch
							label={stage.label}
							description={stage.description}
							value={on}
							onChange={(value) => set({voice_chain: {[stage.switch]: value} as Partial<VoiceChainSettings>})}
							data-flx={`relay.voice.chain.${stage.id}.switch`}
						/>
						{on && stage.id in RelayAudio.chainMeters && (
							<Note>
								{reduction < 0.5 ? (
									<Trans>Not working right now</Trans>
								) : (
									<Trans>Turning down {Math.round(reduction)} dB</Trans>
								)}
							</Note>
						)}
						{on && (
							<SettingsSection
								id={`relay-voice-chain-${stage.id}-adjust`}
								title={<Trans>Adjust</Trans>}
								isAdvanced
								linkable={false}
								data-flx={`relay.voice.chain.${stage.id}.adjust`}
							>
								{stage.sliders.map((slider) => (
									<SliderRow
										key={slider.field}
										id={`chain-${slider.field}`}
										label={slider.label}
										description={slider.description}
										value={Number(chain[slider.field])}
										min={slider.min}
										max={slider.max}
										unit={slider.unit}
										factoryDefault={Number(catalog.defaults.voice_chain[slider.field])}
										onChange={(value) => set({voice_chain: {[slider.field]: value} as Partial<VoiceChainSettings>})}
									/>
								))}
							</SettingsSection>
						)}
					</div>
				);
			})}
		</SettingsSection>
	);
});

/** R24, R25: receive latency, packets, loss recovery, bitrate and what you hear. */
export const QualitySection = observer(({snapshot, catalog}: SectionProps) => {
	const draft = snapshot.draft;
	const [live, setLive] = useState<[number, number, number] | null>(null);
	useEffect(() => RelayHost.subscribe('audio.diagnostics', (value) => {
		const next = (value as {timing?: [number, number, number] | null}).timing ?? null;
		setLive((prev) => prev?.[0] === next?.[0] && prev?.[1] === next?.[1] && prev?.[2] === next?.[2] ? prev : next);
	}), []);
	const timing = snapshot.dirty ? null : live;
	const samples = timing?.[0] ?? snapshot.choices.packet_samples;
	const packet = formatNumber(samples / 48, 'ms');
	const block = formatNumber(timing ? timing[1] / 48 : snapshot.choices.block_ms, 'ms');
	const filter = formatNumber(snapshot.choices.filter_ms, 'ms');
	const custom = catalog.latency_modes.find((m) => m.value === 'custom');
	return (
		<>
			<SettingsSection id="relay-what-you-hear" title={<Trans>What you hear</Trans>} data-flx="relay.voice.hear">
				<Switch
					label={<Trans>Make everyone the same volume</Trans>}
					description={<Trans>Level each person you hear toward the same loudness, before their own volume.</Trans>}
					value={draft.level_voices}
					onChange={(value) => set({level_voices: value})}
					data-flx="relay.voice.level-voices"
				/>
				<Switch
					label={<Trans>Clean up what I hear</Trans>}
					description={<Trans>Remove noise from incoming voices. Adds about 67 ms to what you hear.</Trans>}
					value={draft.clean_incoming}
					onChange={(value) => set({clean_incoming: value})}
					data-flx="relay.voice.clean-incoming"
				/>
			</SettingsSection>
			<SettingsSection
				id="relay-delay-quality"
				title={<Trans>Voice delay and connection stability</Trans>}
				isAdvanced
				data-flx="relay.voice.quality"
			>
				<ChoiceRow<string>
					id="receive-latency"
					label={<Trans>Receive latency</Trans>}
					description={catalog.latency_help}
					value={snapshot.choices.latency_mode}
					options={catalog.latency_modes}
					onChange={(value) => void RelayAudio.patch({choices: {latency_mode: value as never}})}
				/>
				{snapshot.choices.latency_mode === 'custom' && custom && (
					<SliderRow
						id="jitter"
						label={<Trans>Receive buffer</Trans>}
						value={draft.jitter_ms}
						min={custom.min_ms ?? 5}
						max={custom.max_ms ?? 120}
						step={custom.step_ms ?? 5}
						unit="ms"
						factoryDefault={40}
						onChange={(value) => set({jitter_ms: Math.round(value)})}
					/>
				)}
				<ChoiceRow<number>
					id="packet-length"
					label={<Trans>Audio per packet</Trans>}
					description={catalog.packet_help}
					value={snapshot.choices.automatic_packets ? 0 : snapshot.choices.packet_samples}
					options={catalog.packet_lengths}
					onChange={(value) => void RelayAudio.patch({choices: {packet_samples: value as never}})}
				/>
				<Note>
					{timing ? <Trans>Current call</Trans> : <Trans>Starting values</Trans>}
					{' · '}
					<Trans>Packet {packet} · Processing block {block} · Filter delay {filter}</Trans>
					{timing && timing[2] > 0 && (
						<> · <Trans>Microphone delivers {formatNumber(timing[2] / 48, 'ms')} at a time</Trans></>
					)}
				</Note>
				<div className={styles.sliderLabel}>
					<Trans>Help others hear me through brief network losses</Trans>
				</div>
				<RadioGroup
					options={catalog.loss_recovery.map((o) => ({value: o.value, name: o.label, desc: o.description}))}
					value={snapshot.choices.loss_recovery}
					onChange={(value) => void RelayAudio.patch({choices: {loss_recovery: value}})}
					data-flx="relay.voice.loss-recovery"
				/>
				{snapshot.choices.loss_recovery !== 'off' && samples < 480 && (
					<Note>
						<Trans>With 2.5 or 5 ms packets, recovery sends copies of the two packets before each packet while it is on, at about 1.5 times the bitrate. Listeners on an older Relay hear the packets as usual, without the copies.</Trans>
					</Note>
				)}
				<SliderRow
					id="bitrate"
					label={<Trans>Bitrate</Trans>}
					value={draft.bitrate_kbps}
					min={catalog.limits.bitrate_kbps[0]}
					max={catalog.limits.bitrate_kbps[1]}
					step={8}
					unit="kbps"
					factoryDefault={defaultOf(catalog, 'bitrate_kbps')}
					onChange={(value) => set({bitrate_kbps: Math.round(value)})}
				/>
				<FieldError error={RelayAudio.error} field="choices" />
			</SettingsSection>
		</>
	);
});

/** R28: overlay, ducking, whispers and priority speakers. */
export const InGameSection = observer(({snapshot, catalog}: SectionProps) => {
	const draft = snapshot.draft;
	return (
		<SettingsSection
			id="relay-in-game"
			title={<Trans>In-game voice tools</Trans>}
			description={<Trans>Choose an overlay, quieter background apps, whispers or priority speakers.</Trans>}
			isAdvanced
			data-flx="relay.voice.in-game"
		>
			<Switch
				label={<Trans>Show speaking overlay</Trans>}
				description={<Trans>Works with windowed and borderless games; clicks pass through it.</Trans>}
				value={draft.overlay_enabled}
				onChange={(value) => set({overlay_enabled: value})}
				data-flx="relay.voice.overlay"
			/>
			<Switch
				label={<Trans>Lower other applications while someone speaks</Trans>}
				value={draft.ducking_enabled}
				onChange={(value) => set({ducking_enabled: value})}
				data-flx="relay.voice.ducking"
			/>
			{draft.ducking_enabled && (
				<SliderRow
					id="ducking-volume"
					label={<Trans>Other app volume</Trans>}
					value={draft.ducking_volume}
					min={0}
					max={1}
					scale={100}
					step={1}
					unit="%"
					factoryDefault={defaultOf(catalog, 'ducking_volume')}
					onChange={(value) => set({ducking_volume: value})}
				/>
			)}
			<Switch
				label={<Trans>Enable private whispers (hold F8)</Trans>}
				description={
					<Trans>
						Choose a person, a room or a squad from its voice member menu. Whisper uses a separately verified private
						conversation; if its keys are unavailable, no whisper audio is sent.
					</Trans>
				}
				value={draft.whisper_enabled}
				onChange={(value) => set({whisper_enabled: value})}
				data-flx="relay.voice.whisper"
			/>
			<Switch
				label={<Trans>Enable priority speakers</Trans>}
				description={<Trans>Mark a priority speaker from their voice menu. Others get quieter while they talk.</Trans>}
				value={draft.priority_enabled}
				onChange={(value) => set({priority_enabled: value})}
				data-flx="relay.voice.priority"
			/>
			{draft.priority_enabled && (
				<SliderRow
					id="priority-volume"
					label={<Trans>Other speakers volume</Trans>}
					value={draft.priority_volume}
					min={0}
					max={1}
					scale={100}
					step={1}
					unit="%"
					factoryDefault={defaultOf(catalog, 'priority_volume')}
					onChange={(value) => set({priority_volume: value})}
				/>
			)}
		</SettingsSection>
	);
});

/** R27: optional device and network tuning. */
export const ConnectionsSection = observer(({snapshot}: SectionProps) => {
	const draft = snapshot.draft;
	return (
		<SettingsSection
			id="relay-voice-connections"
			title={<Trans>Advanced audio and voice connections</Trans>}
			description={<Trans>Optional device and network tuning. Keep the defaults unless you need a different connection.</Trans>}
			isAdvanced
			data-flx="relay.voice.connections"
		>
			<Switch
				label={<Trans>Use the shortest supported Windows audio period</Trans>}
				description={
					<Trans>
						Relay asks the device for its smallest supported shared audio period. If the device cannot use it, Relay
						automatically uses the normal audio driver. Other apps can keep playing audio.
					</Trans>
				}
				value={draft.low_latency_device}
				onChange={(value) => set({low_latency_device: value})}
				data-flx="relay.voice.low-latency-device"
			/>
			<Switch
				label={<Trans>Use a direct connection when faster</Trans>}
				description={
					<Trans>
						Both participants must enable this. Your network address is shared with the other participant. Encrypted
						voice returns to the server if the direct route fails. Rooms with two people only.
					</Trans>
				}
				value={draft.direct_voice_enabled}
				onChange={(value) => set({direct_voice_enabled: value})}
				data-flx="relay.voice.direct"
			/>
			<Switch
				label={<Trans>Share voice traffic on your local network</Trans>}
				description={
					<Trans>
						Relay can choose your PC or another approved PC on the same network
						to forward encrypted voice for the group. Relay tests the connection first
						and switches back to the server if it fails.
					</Trans>
				}
				value={draft.local_voice_gateways}
				onChange={(value) => set({local_voice_gateways: value})}
				data-flx="relay.voice.local-gateways"
			/>
			<Switch
				label={<Trans>Mark voice packets as high priority</Trans>}
				description={
					<Trans>Turn off if your router has trouble with it. Applies when you next join a call; the network may ignore this hint.</Trans>
				}
				value={draft.voice_qos}
				onChange={(value) => set({voice_qos: value})}
				data-flx="relay.voice.qos"
			/>
			<Switch
				label={<Trans>Use TCP voice if UDP is blocked</Trans>}
				description={
					<Trans>Relay switches to it only while voice packets cannot get through, and back when they can. Account-free connections always have it.</Trans>
				}
				value={draft.tcp_fallback_enabled}
				onChange={(value) => set({tcp_fallback_enabled: value})}
				data-flx="relay.voice.tcp"
			/>
		</SettingsSection>
	);
});

/** R33: reset; live diagnostics come from `audio.diagnostics` events. */
export const TroubleshootingSection: React.FC = observer(() => {
	const [lines, setLines] = useState<Array<string>>([]);
	useEffect(() => {
		const stop = RelayHost.subscribe('audio.diagnostics', (value) => {
			const event = value as {lines?: Array<string>};
			const next = event.lines ?? [];
			setLines((prev) => prev.length === next.length && prev.every((line, i) => line === next[i]) ? prev : next);
		});
		const watch = () => {
			void RelayHost.call('audio.diagnostics.watch', {on: !document.hidden}).catch(() => undefined);
		};
		document.addEventListener('visibilitychange', watch);
		watch();
		return () => {
			document.removeEventListener('visibilitychange', watch);
			stop();
			void RelayHost.call('audio.diagnostics.watch', {on: false}).catch(() => undefined);
		};
	}, []);
	return (
		<SettingsSection
			id="relay-troubleshooting"
			title={<Trans>Troubleshooting</Trans>}
			description={<Trans>Check your current call before changing any settings.</Trans>}
			isAdvanced
			data-flx="relay.voice.troubleshooting"
		>
			{lines.length === 0 ? (
				<Note>
					<Trans>Join a voice channel to see live connection diagnostics.</Trans>
				</Note>
			) : (
				<div className={styles.list}>
					{lines.map((line) => (
						<div key={line} className={styles.listRowMeta}>
							{line}
						</div>
					))}
				</div>
			)}
			<Button variant="danger" small onClick={() => void RelayAudio.reset()} data-flx="relay.voice.reset">
				<Trans>Reset voice and video settings</Trans>
			</Button>
		</SettingsSection>
	);
});
