// SPDX-License-Identifier: AGPL-3.0-or-later
//
// "Set up your sound" (R31): the short first-time dialog the egui app offers
// before the first voice join (audio_setup_ui.rs). Three steps, built on
// Listen to Myself: pick devices, hear yourself, choose how you transmit.
// The voice stream opens it on the first join; the Voice & video tab opens
// it from "Guided sound setup".

import * as Modal from '@app/features/app/components/dialogs/Modal';
import {Button} from '@app/features/ui/button/Button';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import {RadioGroup} from '@app/features/ui/radio_group/RadioGroup';
import {Trans} from '@lingui/react/macro';
import {observer} from 'mobx-react-lite';
import {useEffect, useRef, useState} from 'react';
import {FieldError, LevelMeter, Note} from '../components/RelayControls';
import styles from '../components/RelaySettings.module.css';
import {RelayHost} from '../host/RelayHost';
import RelayAudio from '../state/RelayAudioSettings';
import {InputOutputSection} from '../settings/voice/VoiceSections';

type Step = 'devices' | 'listen' | 'mode';

export const SoundSetupModal = observer(({onFinished}: {onFinished?: () => void}) => {
	const [step, setStep] = useState<Step>('devices');
	useEffect(() => {
		void RelayAudio.open();
		return () => void RelayAudio.close();
	}, []);
	// A voice join waits for this dialog, so every way out of it must answer:
	// Done and Skip here, the close button and Escape when the dialog goes away.
	const answered = useRef(false);
	useEffect(
		() => () => {
			if (answered.current) return;
			answered.current = true;
			void RelayHost.call('audio.setup.done', {finished: false}).catch(() => undefined);
			onFinished?.();
		},
		[],
	);
	const finish = async (save: boolean) => {
		if (answered.current) return;
		answered.current = true;
		try {
			if (save) await RelayAudio.save();
			if (RelayAudio.listening) await RelayAudio.stopListen();
			await RelayHost.call('audio.setup.done', {finished: save});
		} catch (error) {
			console.error('[relay] could not finish the sound setup', error);
		}
		ModalCommands.pop();
		onFinished?.();
	};
	const {snapshot, catalog} = RelayAudio;
	return (
		<Modal.Root size="medium" centered data-flx="relay.sound-setup.root">
			<Modal.Header title={<Trans>Set up your sound</Trans>} data-flx="relay.sound-setup.header" />
			<Modal.Content data-flx="relay.sound-setup.content">
				<Modal.ContentLayout>
					{!snapshot || !catalog ? null : step === 'devices' ? (
						<>
							<Modal.Description>
								<Trans>Choose the microphone and headphones you use for calls.</Trans>
							</Modal.Description>
							<InputOutputSection snapshot={snapshot} catalog={catalog} />
						</>
					) : step === 'listen' ? (
						<div className={styles.stack}>
							<Modal.Description>
								<Trans>
									Put on headphones and talk normally. You hear yourself the way others will. Nothing is sent.
								</Trans>
							</Modal.Description>
							<Button
								variant={RelayAudio.listening ? 'secondary' : 'primary'}
								onClick={() => (RelayAudio.listening ? RelayAudio.stopListen() : RelayAudio.startListen())}
								data-flx="relay.sound-setup.listen"
							>
								{RelayAudio.listening ? <Trans>Stop Listening</Trans> : <Trans>Listen to Myself</Trans>}
							</Button>
							{RelayAudio.meter && <LevelMeter level={RelayAudio.meter.level} marker={RelayAudio.meter.open_level} />}
							<Note>
								<Trans>Aim for the green bar to move when you speak and stay short of the right edge.</Trans>
							</Note>
							<FieldError error={RelayAudio.error} />
						</div>
					) : (
						<>
							<Modal.Description>
								<Trans>How should Relay know when you are talking?</Trans>
							</Modal.Description>
							<RadioGroup
								options={catalog.transmission.map((o) => ({value: o.value, name: o.label, desc: o.description}))}
								value={snapshot.draft.transmission}
								onChange={(value) => void RelayAudio.patch({settings: {transmission: value}})}
								data-flx="relay.sound-setup.mode"
							/>
						</>
					)}
				</Modal.ContentLayout>
			</Modal.Content>
			<Modal.Footer data-flx="relay.sound-setup.footer">
				<Button variant="secondary" onClick={() => void finish(false)} data-flx="relay.sound-setup.skip">
					<Trans>Skip</Trans>
				</Button>
				{step !== 'mode' ? (
					<Button onClick={() => setStep(step === 'devices' ? 'listen' : 'mode')} data-flx="relay.sound-setup.next">
						<Trans>Next</Trans>
					</Button>
				) : (
					<Button onClick={() => void finish(true)} submitting={RelayAudio.busy} data-flx="relay.sound-setup.done">
						<Trans>Done</Trans>
					</Button>
				)}
			</Modal.Footer>
		</Modal.Root>
	);
});
