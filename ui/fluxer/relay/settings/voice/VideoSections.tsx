// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Relay extras on the Voice & video tab that are not part of the audio
// draft: camera and screen-share settings (R32), the LAN voice profile (R34),
// squads (R35) and event sounds (R36). Camera test and the share picker are
// the voice thread's (call view); these sections only change settings.

import {SettingsSection} from '@app/features/app/components/dialogs/shared/SettingsSection';
import {Button} from '@app/features/ui/button/Button';
import {Switch} from '@app/features/ui/components/form/FormSwitch';
import {msg} from '@lingui/core/macro';
import {Trans, useLingui} from '@lingui/react/macro';
import {useCallback, useEffect, useState} from 'react';
import {ChoiceRow, FieldError, Note, SliderRow} from '../../components/RelayControls';
import styles from '../../components/RelaySettings.module.css';
import {RelayError, RelayHost} from '../../host/RelayHost';
import {RelayScreens} from '../../screens';

interface Capture {
	quality: 'P480' | 'P720' | 'P1080' | 'P1440' | 'P2160' | 'Source';
	fps: number;
	codec: 'Auto' | 'Software' | 'Hardware';
	application_audio: boolean;
	adaptive_video: boolean;
	bitrate: string;
	priority: 'Auto' | 'Detail' | 'Motion';
	layered_screen: boolean;
}

interface VideoSettings {
	camera: Capture;
	screen: Capture;
	camera_preset: string;
	screen_preset: string;
}

const QUALITIES = [
	{value: 'P480', label: '480p'},
	{value: 'P720', label: '720p'},
	{value: 'P1080', label: '1080p'},
	{value: 'P1440', label: '1440p'},
	{value: 'P2160', label: '4K'},
	{value: 'Source', label: 'Source'},
] as const;
const RATES = [15, 24, 30, 60].map((fps) => ({value: fps, label: `${fps} fps`}));
const ENCODERS = [
	{value: 'Auto', label: 'Automatic'},
	{value: 'Hardware', label: 'Hardware (H.264)'},
	{value: 'Software', label: 'Software (VP8)'},
] as const;

function useRelay<T>(method: 'video.settings.get' | 'lan.profile.get' | 'sounds.get', topic?: 'audio') {
	const [value, setValue] = useState<T | null>(null);
	const [error, setError] = useState<RelayError | null>(null);
	const reload = useCallback(() => {
		RelayHost.call<T>(method).then(setValue).catch(setError);
	}, [method]);
	useEffect(() => {
		reload();
		return topic ? RelayHost.subscribe(topic, reload) : undefined;
	}, [reload, topic]);
	return {value, setValue, error, setError, reload};
}

/** R32 */
export function VideoSection() {
	const {i18n} = useLingui();
	const {value: video, setValue, error, setError} = useRelay<VideoSettings>('video.settings.get');
	if (!video) return <FieldError error={error} />;
	const patch = (change: Record<string, unknown>) => {
		setError(null);
		RelayHost.call<VideoSettings>('video.settings.patch', change).then(setValue).catch(setError);
	};
	return (
		<>
			<SettingsSection
				id="video"
				title={<Trans>Camera</Trans>}
				description={<Trans>Resolution and frame rate for your next camera session.</Trans>}
			>
				<div className={styles.stack}>
					<Note>
						<Trans>Your camera turns on only while you test it here or share it in a call.</Trans>
					</Note>
					<ChoiceRow
						id="camera-quality"
						label={<Trans>Camera Quality</Trans>}
						value={video.camera.quality}
						options={QUALITIES}
						onChange={(quality) => patch({camera: {quality}})}
					/>
					<ChoiceRow
						id="camera-fps"
						label={<Trans>Frame rate</Trans>}
						value={video.camera.fps}
						options={RATES}
						onChange={(fps) => patch({camera: {fps}})}
					/>
				</div>
			</SettingsSection>
			<SettingsSection id="relay-video-screen" title={<Trans>Screen Share</Trans>}>
				<div className={styles.stack}>
					<Note>
						<Trans>Choose a display or application window each time you go live.</Trans>
					</Note>
					<ChoiceRow
						id="screen-quality"
						label={<Trans>Maximum resolution</Trans>}
						value={video.screen.quality}
						options={QUALITIES}
						onChange={(quality) => patch({screen: {quality}})}
					/>
					<ChoiceRow
						id="screen-fps"
						label={<Trans>Maximum frame rate</Trans>}
						value={video.screen.fps}
						options={RATES}
						onChange={(fps) => patch({screen: {fps}})}
					/>
					<Switch
						label={<Trans>Adapt screen quality automatically</Trans>}
						description={<Trans>Lower resolution or frame rate when your connection, your processor or a viewer cannot keep up. Restore quality when conditions improve. Applies to your next share.</Trans>}
						value={video.screen.adaptive_video}
						onChange={(adaptive_video) => patch({screen: {adaptive_video}})}
					/>
					{video.screen.adaptive_video && (
						<ChoiceRow<Capture['priority']>
							id="screen-priority"
							label={<Trans>When screen quality drops</Trans>}
							value={video.screen.priority}
							options={[
								{value: 'Auto', label: i18n._(msg({message: 'Automatic'}))},
								{value: 'Detail', label: i18n._(msg({message: 'Keep text sharp'}))},
								{value: 'Motion', label: i18n._(msg({message: 'Keep motion smooth'}))},
							]}
							onChange={(priority) => patch({screen: {priority}})}
						/>
					)}
					<Switch
						label={<Trans>Share Application Audio</Trans>}
						description={
							<Trans>
								Include the selected window's process audio when screen sharing. You can change this in the share picker.
							</Trans>
						}
						value={video.screen.application_audio}
						onChange={(application_audio) => patch({screen: {application_audio}})}
					/>
					<Switch
						label={<Trans>Help Viewers on Slow Connections</Trans>}
						description={
							<Trans>
								Sends your screen as one layered VP9 stream. Viewers whose connection cannot keep up get a half-size or
								lower frame rate picture instead of a frozen one, and everyone else keeps full quality. Uses the
								software encoder, which takes more processor time than hardware encoding. Restart sharing to apply.
							</Trans>
						}
						value={video.screen.layered_screen}
						onChange={(layered_screen) => patch({screen: {layered_screen}})}
					/>
					{video.screen.layered_screen && video.screen.codec === 'Hardware' && (
						<Note><Trans>Hardware encoding takes priority. Choose Automatic under Advanced video encoding to send quality layers to viewers.</Trans></Note>
					)}
				</div>
			</SettingsSection>
			<SettingsSection
				id="relay-video-encoding"
				title={<Trans>Advanced video encoding</Trans>}
				description={<Trans>Select automatic hardware acceleration or a software encoder.</Trans>}
				isAdvanced
				defaultExpanded={false}
			>
				<div className={styles.stack}>
					<ChoiceRow
						id="camera-encoder"
						label={<Trans>Camera encoder</Trans>}
						value={video.camera.codec}
						options={ENCODERS}
						onChange={(codec) => patch({camera: {codec}})}
					/>
					<ChoiceRow
						id="screen-encoder"
						label={<Trans>Screen share encoder</Trans>}
						value={video.screen.codec}
						options={ENCODERS}
						onChange={(codec) => patch({screen: {codec}})}
					/>
					<Note>
						<Trans>
							Automatic tries hardware H.264 and can fall back to software VP8. Target frame rates depend on your device
							and connection. Restart sharing to apply changes.
						</Trans>
					</Note>
				</div>
			</SettingsSection>
			<FieldError error={error} />
		</>
	);
}

interface LanProfile {
	on: boolean;
	/** The user changed a voice setting after turning it on. */
	partly: boolean;
	/** The community's server is on the local network. */
	suggested: boolean;
}

/** R34 */
export function LanProfileSection() {
	const {value: lan, error, setError, reload} = useRelay<LanProfile>('lan.profile.get', 'audio');
	if (!lan) return <FieldError error={error} />;
	const set = (on: boolean) => {
		setError(null);
		RelayHost.call('lan.profile.set', {on}).then(reload).catch(setError);
	};
	return (
		<SettingsSection id="relay-lan-profile" title={<Trans>Voice on a local network</Trans>} isAdvanced defaultExpanded={lan.on}>
			<div className={styles.stack}>
				<Switch
					label={<Trans>Use the LAN profile for voice</Trans>}
					description={<Trans>Shortcut: Ctrl + Shift + L while Relay is focused.</Trans>}
					value={lan.on}
					onChange={set}
				/>
				{lan.on && lan.partly && (
					<>
						<Note>
							<Trans>
								You changed a voice setting after turning the LAN profile on, so it is no longer fully applied. Turn it
								off to restore your earlier values.
							</Trans>
						</Note>
						<div className={styles.row}>
							<Button small variant="secondary" onClick={() => set(false)}>
								<Trans>Restore earlier voice settings</Trans>
							</Button>
						</div>
					</>
				)}
				{!lan.on && lan.suggested && (
					<Note>
						<Trans>This community's server is on your local network, so the LAN profile may suit this call.</Trans>
					</Note>
				)}
				<FieldError error={error} />
			</div>
		</SettingsSection>
	);
}

/** R35: the list itself is a dialog, as in egui. */
export function SquadsSection() {
	return (
		<SettingsSection
			id="relay-squads"
			title={<Trans>Squads</Trans>}
			description={
				<Trans>
					Named whisper groups, saved on this PC for each community. Point the whisper at a squad, then hold F8. Ctrl +
					Shift + S picks the next squad.
				</Trans>
			}
		>
			<div className={styles.row}>
				<Button small variant="secondary" onClick={() => void RelayScreens.openSquads()}>
					<Trans>Manage squads</Trans>
				</Button>
			</div>
		</SettingsSection>
	);
}

interface Sounds {
	enabled: boolean;
	/** 0..1 */
	volume: number;
	groups: Array<{
		title: string;
		events: Array<{
			id: string;
			label: string;
			/** Library sound id, or null for the default. */
			sound: string | null;
			default_name: string;
			unavailable: boolean;
		}>;
	}>;
	library: Array<{id: string; name: string}>;
	problem?: string | null;
}

/** R36: Relay plays event sounds natively, from its own WAV library. */
export function SoundsSection({id = 'relay-sounds'}: {id?: string} = {}) {
	// A chosen WAV is copied in Rust; its `audio` event redraws the list.
	const {value: sounds, error, setError, reload} = useRelay<Sounds>('sounds.get', 'audio');
	if (!sounds) return <FieldError error={error} />;
	const patch = (change: Record<string, unknown>) => {
		setError(null);
		RelayHost.call('sounds.patch', change).then(reload).catch(setError);
	};
	return (
		<SettingsSection
			id={id}
			title={<Trans>Sounds</Trans>}
			description={<Trans>Make every notification and call sound your own.</Trans>}
		>
			<div className={styles.stack}>
				<Switch
					label={<Trans>Enable Sounds</Trans>}
					description={<Trans>Play event sounds. Notification rules and Do Not Disturb still apply.</Trans>}
					value={sounds.enabled}
					onChange={(enabled) => patch({enabled})}
				/>
				<SliderRow
					id="sounds-volume"
					label={<Trans>Master volume</Trans>}
					value={sounds.volume}
					min={0}
					max={1}
					step={0.05}
					scale={100}
					unit="%"
					factoryDefault={0.25}
					onChange={(volume) => patch({volume})}
				/>
				{sounds.problem && (
					<p className={styles.fieldError}>
						<Trans>Some saved sounds could not be loaded</Trans>: {sounds.problem}
					</p>
				)}
				<Note>
					<Trans>
						Choose a built-in sound or import your own WAV file, up to 5 seconds and 10 MB. Imported sounds are copied
						into Relay, so moving the original file is fine.
					</Trans>
				</Note>
				{sounds.groups.map((group) => (
					<div key={group.title} className={styles.stack}>
						<div className={styles.cardTitle}>{group.title}</div>
						{group.events.map((event) => (
							<div key={event.id} className={styles.listRow}>
								<div className={styles.listRowMain}>
									<ChoiceRow
										id={`sound-${event.id}`}
										label={event.label}
										value={event.sound ?? ''}
										options={[
											{value: '', label: `Default · ${event.default_name}`},
											...sounds.library.map((s) => ({value: s.id, label: s.name})),
										]}
										onChange={(sound) => patch({events: {[event.id]: sound === '' ? null : sound}})}
									/>
									{event.unavailable && (
										<span className={styles.fieldError}>
											<Trans>This sound is unavailable. Relay will use the default until you choose a replacement.</Trans>
										</span>
									)}
								</div>
								<Button small variant="secondary" onClick={() => void RelayHost.call('sounds.preview', {event: event.id}).catch(setError)}>
									<Trans>Preview</Trans>
								</Button>
								<Button
									small
									variant="secondary"
									onClick={() => RelayHost.call('sounds.import', {event: event.id}).then(reload).catch(setError)}
								>
									<Trans>Choose WAV…</Trans>
								</Button>
							</div>
						))}
					</div>
				))}
				<FieldError error={error} />
			</div>
		</SettingsSection>
	);
}
