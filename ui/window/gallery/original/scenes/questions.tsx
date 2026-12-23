// SPDX-License-Identifier: AGPL-3.0-or-later
import {showChannelDeleteFailedModal} from '@app/features/app/components/alerts/ChannelDeleteFailedModal';
import {showDmActionErrorModal} from '@app/features/app/components/alerts/DmActionErrorModal';
import {showExpressionCloneFailedModal} from '@app/features/app/components/alerts/ExpressionCloneFailedModal';
import {FeatureTemporarilyDisabledModal} from '@app/features/app/components/alerts/FeatureTemporarilyDisabledModal';
import {showGenericErrorModal} from '@app/features/app/components/alerts/GenericErrorModalCommands';
import {RateLimitedConfirmModal} from '@app/features/app/components/alerts/RateLimitedConfirmModal';
import {showVoiceMemberModerationFailedModal} from '@app/features/app/components/alerts/VoiceMemberModerationFailedModal';
import {ConfirmModal} from '@app/features/app/components/dialogs/ConfirmModal';
import {CopyLinkSection} from '@app/features/app/components/dialogs/shared/CopyLinkSection';
import {SettingsTabContainer, SettingsTabContent, SettingsTabSection} from '@app/features/app/components/dialogs/shared/SettingsTabLayout';
import {StatusSlate} from '@app/features/app/components/dialogs/shared/StatusSlate';
import {HttpError} from '@app/features/platform/types/EndpointError';
import {Checkbox} from '@app/features/ui/checkbox/Checkbox';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import {modal} from '@app/features/ui/commands/ModalCommands';
import {Switch} from '@app/features/ui/components/form/FormSwitch';
import {CrownIcon} from '@phosphor-icons/react';
import {type ReactElement, useState} from 'react';
import {log, scene} from '../scene';
import {Page} from './dialogs';

const push = (window: () => ReactElement) => () => ModalCommands.push(modal(window));
const wait = (ms: number) => new Promise<void>((done) => setTimeout(done, ms));

scene('questions/confirm', () => (
	<Page
		all={{
			says: push(() => <ConfirmModal title="Only so you know" description="Nothing to choose." />),
			asks: push(() => <ConfirmModal title="Delete it?" description={<b>For good.</b>} primaryText="Delete" primaryVariant="danger" onPrimary={(c) => log('primary', c)} />),
			slow: push(() => <ConfirmModal title="Slow" description="x" primaryText="Do it" onPrimary={async (c) => { log('primary', c); await wait(700); log('done'); }} onSecondary={(c) => log('secondary', c)} secondaryText="No" />),
			stays: push(() => <ConfirmModal title="Stays" description="x" primaryText="Do it" size="medium" disableAutoDismiss secondaryText={false} onPrimary={() => log('primary')} showShiftBypassConfirmationTip />),
			tick: push(() => <ConfirmModal title="Tick" description="x" primaryText="Do it" onPrimary={(c) => log('primary', c)} onSecondary={(c) => log('secondary', c)} checkboxContent={<Checkbox>Messages too</Checkbox>} />),
			toggle: push(() => <ConfirmModal title="Switch" description="x" primaryText="Do it" onPrimary={(c) => log('primary', c)} toggleSwitchContent={<Switch label="Messages too" value={false} onChange={() => {}} />} />),
			second: push(() => <ConfirmModal title="Only the second" description="x" onSecondary={(c) => log('secondary', c)} />),
			opens: push(() => <ConfirmModal title="Opens" description="x" primaryText="Next" onPrimary={() => push(() => <ConfirmModal title="Next" description="y" />)()} />),
		}}
	/>
));
const error = (code: string, message?: string) => new HttpError({method: 'GET', path: '/x', status: 400, body: {code, message}} as any);
const all = (codes: Array<string>, show: (error: unknown) => void) => () => { for (const code of codes) show(error(code)); };
scene('questions/alerts', () => (
	<Page
		all={{
			generic: () => showGenericErrorModal({message: 'Failed to save'}),
			titled: () => showGenericErrorModal({title: 'Titled', message: () => <i>Slanted</i>}),
			deferred: () => showGenericErrorModal({title: () => 'Later', message: 'x', defer: true}),
			paused: push(() => <FeatureTemporarilyDisabledModal />),
			limited: push(() => <RateLimitedConfirmModal title="Too fast" />),
			seconds: push(() => <RateLimitedConfirmModal title="Too fast" retryAfter={0.2} />),
			minutes: push(() => <RateLimitedConfirmModal title="Too fast" retryAfter={120} onRetry={() => log('retry')} />),
			both: push(() => <RateLimitedConfirmModal title="Too fast" retryAfter={180.5} describe={(d) => `So long: ${d}`} />),
			unknown: push(() => <RateLimitedConfirmModal title="Too fast" onRetry={() => log('retry')} describe={(d) => `So long: ${d}`} />),
			channel: all(['MISSING_PERMISSIONS', 'UNKNOWN_CHANNEL', 'RATE_LIMITED', 'X'], (e) => showChannelDeleteFailedModal(e)),
			category: all(['MISSING_PERMISSIONS', 'UNKNOWN_CHANNEL', 'RATE_LIMITED', 'X'], (e) => showChannelDeleteFailedModal(e, 'category')),
			emoji: all(['MISSING_PERMISSIONS', 'MISSING_ACCESS', 'MAX_EMOJIS', 'UNKNOWN_STICKER', 'X'], (e) => showExpressionCloneFailedModal(e, 'emoji', 'Garden')),
			sticker: all(['MAX_STICKERS', 'UNKNOWN_EMOJI', 'X'], (e) => showExpressionCloneFailedModal(e, 'sticker', 'Garden')),
			voice: all(['MISSING_PERMISSIONS', 'USER_NOT_IN_VOICE', 'UNKNOWN_MEMBER', 'X'], (e) => showVoiceMemberModerationFailedModal(e, {id: 'fallback', message: 'Fallback'})),
			dm: all(['NEW_CONVERSATIONS_LIMITED', 'CANNOT_SEND_MESSAGES_TO_USER', 'COMMUNITY_MEMBER_DMS_DISABLED', 'UNKNOWN_USER', 'RATE_LIMITED', 'MAX_GROUP_DM_RECIPIENTS', 'MAX_GROUP_DMS', 'X'], showDmActionErrorModal),
			'dm-said': () => { showDmActionErrorModal(error('COMMUNITY_MEMBER_DMS_DISABLED', 'Said by the server')); showDmActionErrorModal(error('UNKNOWN_USER', 'Not shown')); },
		}}
	/>
));
scene('questions/slate', () => (
	<>
		<StatusSlate Icon={CrownIcon} title="Nothing here" description="There is nothing to see." />
		<StatusSlate Icon={CrownIcon} title="It failed" description={<i>Try</i>} iconClassName="mine" iconStyle={{color: 'gold'}} actions={[{text: 'Again', onClick: () => log('again')}, {text: 'Wide', onClick: () => log('wide'), variant: 'danger', fitContent: false}, {text: 'Busy', onClick: () => log('busy'), submitting: true}]} />
		<div style={{height: 200}}><StatusSlate Icon={CrownIcon} title="High" description="x" fullHeight /></div>
	</>
));
scene('questions/copy-link', () => {
	const [value, setValue] = useState('https://relay.example/abc');
	return (
		<>
			<button type="button" id="empty" onClick={() => setValue('')}>empty</button>
			<CopyLinkSection label="Link" value={value} onCopy={async () => { log('copy'); return true; }} onInputClick={() => log('input')}><p>Below</p></CopyLinkSection>
			<CopyLinkSection label={<b>Fails</b>} value={value} placeholder="None yet" onCopy={async () => { log('fail'); return false; }} />
			<CopyLinkSection label="Off" value={value} copyDisabled onCopy={async () => true} />
			<CopyLinkSection label="Own" value={value} rightElement={<i>own</i>} onCopy={async () => true} inputProps={{'aria-label': 'Own link'} as object} />
			<CopyLinkSection label="Bare" value={value} />
		</>
	);
});
scene('questions/tab-layout', () => (
	<SettingsTabContainer className="a">
		<SettingsTabContent className="b">
			<SettingsTabSection id="one" title="One" description="About one" actions={<button type="button">Do</button>} className="c">Content</SettingsTabSection>
			<SettingsTabSection title="Two">Content</SettingsTabSection>
			<SettingsTabSection description="Three">Content</SettingsTabSection>
			<SettingsTabSection actions={<b>x</b>}>Content</SettingsTabSection>
			<SettingsTabSection>Content</SettingsTabSection>
		</SettingsTabContent>
	</SettingsTabContainer>
));
