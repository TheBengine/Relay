// SPDX-License-Identifier: AGPL-3.0-or-later
import {AnnouncementChannelIcon} from '@app/features/ui/components/icons/AnnouncementChannelIcon';
import {BlueskyIcon} from '@app/features/ui/components/icons/BlueskyIcon';
import {DiscoverableBadgeIcon} from '@app/features/ui/components/icons/DiscoverableBadgeIcon';
import {EncryptedVoiceChannelIcon} from '@app/features/ui/components/icons/EncryptedVoiceChannelIcon';
import {FluxerIconMark} from '@app/features/ui/components/icons/FluxerIconMark';
import {FluxerStaffIcon} from '@app/features/ui/components/icons/FluxerStaffIcon';
import {ForumChannelIcon} from '@app/features/ui/components/icons/ForumChannelIcon';
import {InboxIcon} from '@app/features/ui/components/icons/InboxIcon';
import {LinkChannelIcon} from '@app/features/ui/components/icons/LinkChannelIcon';
import {LockedAnnouncementChannelIcon} from '@app/features/ui/components/icons/LockedAnnouncementChannelIcon';
import {LockedForumChannelIcon} from '@app/features/ui/components/icons/LockedForumChannelIcon';
import {LockedLinkChannelIcon} from '@app/features/ui/components/icons/LockedLinkChannelIcon';
import {LockedMediaChannelIcon} from '@app/features/ui/components/icons/LockedMediaChannelIcon';
import {LockedStageChannelIcon} from '@app/features/ui/components/icons/LockedStageChannelIcon';
import {LockedTextChannelIcon} from '@app/features/ui/components/icons/LockedTextChannelIcon';
import {LockedVoiceChannelIcon} from '@app/features/ui/components/icons/LockedVoiceChannelIcon';
import {MatureAnnouncementChannelIcon} from '@app/features/ui/components/icons/MatureAnnouncementChannelIcon';
import {MatureForumChannelIcon} from '@app/features/ui/components/icons/MatureForumChannelIcon';
import {MatureLinkChannelIcon} from '@app/features/ui/components/icons/MatureLinkChannelIcon';
import {MatureMediaChannelIcon} from '@app/features/ui/components/icons/MatureMediaChannelIcon';
import {MatureStageChannelIcon} from '@app/features/ui/components/icons/MatureStageChannelIcon';
import {MatureTextChannelIcon} from '@app/features/ui/components/icons/MatureTextChannelIcon';
import {MatureVoiceChannelIcon} from '@app/features/ui/components/icons/MatureVoiceChannelIcon';
import {MediaChannelIcon} from '@app/features/ui/components/icons/MediaChannelIcon';
import {PartneredBadgeIcon} from '@app/features/ui/components/icons/PartneredBadgeIcon';
import {PrivateThreadChannelIcon} from '@app/features/ui/components/icons/PrivateThreadChannelIcon';
import {SlashCommandIcon} from '@app/features/ui/components/icons/SlashCommandIcon';
import {StageChannelIcon} from '@app/features/ui/components/icons/StageChannelIcon';
import {TextChannelIcon} from '@app/features/ui/components/icons/TextChannelIcon';
import {ThreadChannelIcon} from '@app/features/ui/components/icons/ThreadChannelIcon';
import {UnverifiedConnectionIcon} from '@app/features/ui/components/icons/UnverifiedConnectionIcon';
import {VerifiedBadgeIcon} from '@app/features/ui/components/icons/VerifiedBadgeIcon';
import {VerifiedConnectionIcon} from '@app/features/ui/components/icons/VerifiedConnectionIcon';
import {VoiceChannelIcon} from '@app/features/ui/components/icons/VoiceChannelIcon';
import * as Directional from '@app/features/ui/icons/DirectionalIcons';
import {scene} from '../scene';

const TAKING = {LockedMediaChannelIcon, LockedStageChannelIcon, MatureForumChannelIcon, MatureMediaChannelIcon, MatureStageChannelIcon, MediaChannelIcon, PrivateThreadChannelIcon, StageChannelIcon, ThreadChannelIcon, AnnouncementChannelIcon, EncryptedVoiceChannelIcon, FluxerStaffIcon, ForumChannelIcon, InboxIcon, LinkChannelIcon, LockedAnnouncementChannelIcon, LockedForumChannelIcon, LockedLinkChannelIcon, LockedTextChannelIcon, LockedVoiceChannelIcon, MatureAnnouncementChannelIcon, MatureLinkChannelIcon, MatureTextChannelIcon, MatureVoiceChannelIcon, SlashCommandIcon, TextChannelIcon, VoiceChannelIcon};
const SMALL = {BlueskyIcon, DiscoverableBadgeIcon, PartneredBadgeIcon, UnverifiedConnectionIcon, VerifiedBadgeIcon, VerifiedConnectionIcon};
const {getCollapsedCaretAngle, ...DIRECTIONAL} = Directional;
const Several = ({icons}: {icons: Record<string, React.ElementType>}) => (
	<>
		{Object.entries(icons).map(([name, Icon]) => (
			<div key={name}>
				{name}
				<Icon size={24} />
				<Icon size="1.5em" weight="bold" className="mine" style={{opacity: 0.5}} />
				<Icon size={33} weight="regular" color="crimson" data-flx="own" aria-hidden={false} id={name} />
				<Icon size={20} mirrored={false} alt="Said" />
			</div>
		))}
	</>
);

scene('icons/own', () => <Several icons={TAKING} />);
scene('icons/own-size', () => Object.entries(TAKING).map(([name, Icon]) => <Icon key={name} />));
scene('icons/directional', () => (
	<>
		<Several icons={DIRECTIONAL} />
		<Directional.ArrowLeftIcon mirrored />
		{getCollapsedCaretAngle()}
	</>
));
scene('icons/badges', () => (
	<>
		{Object.entries(SMALL).map(([name, Icon]) => (
			<div key={name}>
				<Icon /> <Icon size={40} className="mine" /> <Icon size={13} />
			</div>
		))}
		<FluxerIconMark width={40} aria-label="Fluxer" />
		<FluxerIconMark className="mine" height="3rem" data-flx="own" role="presentation" />
	</>
));
