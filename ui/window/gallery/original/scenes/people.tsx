// SPDX-License-Identifier: AGPL-3.0-or-later
import {GuildAcronym} from '@app/features/guild/components/GuildAcronym';
import {GuildIcon} from '@app/features/guild/components/popouts/GuildIcon';
import {GuildMember} from '@app/features/member/models/GuildMember';
import GuildMembers from '@app/features/member/state/GuildMembers';
import Presence from '@app/features/presence/state/Presence';
import {AvatarStack} from '@app/features/ui/avatars/AvatarStack';
import {AvatarWithPresence} from '@app/features/ui/avatars/AvatarWithPresence';
import {Avatar} from '@app/features/ui/components/Avatar';
import {MentionBadge, MentionBadgeAnimated} from '@app/features/ui/components/MentionBadge';
import {MockAvatar} from '@app/features/ui/components/MockAvatar';
import {ListStatusAwareAvatar, StatusAwareAvatar} from '@app/features/ui/components/StatusAwareAvatar';
import {SVGMasks} from '@app/features/ui/components/SVGMasks';
import {User} from '@app/features/user/models/User';
import {useEffect, useState} from 'react';
import {answers, log, scene} from '../scene';
import {running} from '../runtime';

const GUILD = '5000000000000000002';
const person = (n: number, username: string, more: object = {}) => ({id: `100000000000000010${n}`, username, discriminator: '0001', global_name: null, avatar: null, flags: 0, ...more});
const wired = [
	person(0, 'plain'), person(1, 'still', {avatar: 'still', global_name: 'Still One'}), person(2, 'moving', {avatar: 'a_moving'}), person(3, 'lost', {avatar: 'lost'}),
	person(4, 'machine', {bot: true}), person(5, 'system', {system: true}), person(6, 'member', {avatar: 'own'}), person(7, 'unset', {avatar: 'own'}),
] as Array<any>;
running.put();
const people = wired.map((w) => new User(w));
const [plain, still, moving, lost, machine, system, member, unset] = people;
const joined = (w: any, more: object) => new GuildMember(GUILD, {user: w, roles: [], joined_at: '2026-01-01T00:00:00.000Z', mute: false, deaf: false, ...more} as any, {cacheUser: false});
const members: Record<string, GuildMember> = {[member.id]: joined(wired[6], {nick: 'Nick', avatar: 'a_here'}), [unset.id]: joined(wired[7], {profile_flags: 1})};
const status: Record<string, string> = {[still.id]: 'online', [moving.id]: 'dnd', [lost.id]: 'idle', [member.id]: 'online', [system.id]: 'online'};
running.takeBack();
const own = answers([
	[GuildMembers, 'getMember', (guild: string, user: string) => (guild === GUILD ? members[user] : undefined)],
	[Presence, 'getStatus', (id: string) => status[id] ?? 'offline'],
	[Presence, 'isMobile', (id: string) => id === still.id],
]);
const useStores = () => {
	own.put();
	useEffect(() => own.takeBack, []);
};

const Row = ({children}: {children: React.ReactNode}) => <div style={{display: 'flex', gap: 8, alignItems: 'center', marginBottom: 6}}>{children}</div>;
const Toggle = ({id, flip}: {id: string; flip: (to: (on: boolean) => boolean) => void}) => <button type="button" id={id} onClick={() => flip((on) => !on)}>{id}</button>;

/** Shown on a click, as pictures come in their own time. */
const later = (name: string, Shown: React.FC) => scene(name, () => {
	useStores();
	const [on, setOn] = useState(false);
	return on ? <Shown /> : <button type="button" id="show" onClick={() => setOn(true)}>show</button>;
});

later('avatars/people', () => {
	const [force, setForce] = useState(false);
	const [ignoring, setIgnoring] = useState(false);
	return (
		<>
			<SVGMasks />
			<Row>{people.map((p) => <Avatar key={p.id} user={p} size={40} />)}</Row>
			<Row>{people.map((p) => <Avatar key={p.id} user={p} size={48} guildId={GUILD} status="online" isClickable data-flx={`own-${p.username}`} />)}</Row>
			<Row>
				<Avatar user={plain} size={32} status="strange" isTyping isMobileStatus className="mine" mediaSize={512} />
				<Avatar user={still} size={32} mediaSize={512} avatarUrl={null} />
				<Avatar user={still} size={32} avatarUrl="/media/avatars/x/given.webp" hoverAvatarUrl="/media/avatars/x/a_given.webp" status="dnd" disableStatusTooltip showOffline={false} />
				<Avatar user={moving} size={32} hoverAvatarUrl={null} />
				<Avatar user={still} size={32} style={{width: 60, height: 20}} />
			</Row>
			<Row><Avatar user={moving} size={80} forceAnimate={force} forceAnimateIgnoringSettings={ignoring} status="idle" animateStatusCutout data-flx="moves" /></Row>
			<Toggle id="force" flip={setForce} /><Toggle id="ignoring" flip={setIgnoring} />
		</>
	);
});
later('avatars/status-aware', () => (
	<>
		<SVGMasks />
		<StatusAwareAvatar user={null} size={40} />
		<Row>{people.map((p) => <StatusAwareAvatar key={p.id} user={p} size={40} />)}</Row>
		<Row>{people.map((p) => <ListStatusAwareAvatar key={p.id} user={p} size={40} guildId={GUILD} showOffline={false} isClickable className="mine" />)}</Row>
		<Row>
			<StatusAwareAvatar user={still} size={40} disablePresence />
			<StatusAwareAvatar user={still} size={40} status="dnd" />
			<StatusAwareAvatar user={still} size={40} isMobile={false} disableStatusTooltip />
			<StatusAwareAvatar user={plain} size={40} status="online" isMobile isTyping />
			<StatusAwareAvatar user={moving} size={40} forceAnimate mediaSize={256} avatarUrl="/media/avatars/x/given.webp" hoverAvatarUrl={null} />
			<StatusAwareAvatar user={moving} size={40} forceAnimateIgnoringSettings />
		</Row>
	</>
));
later('avatars/voice', () => {
	const [speaking, setSpeaking] = useState(false);
	return (
		<>
			<SVGMasks />
			<Row>{people.map((p) => <AvatarWithPresence key={p.id} user={p} size={32} />)}</Row>
			<Row>{people.map((p) => <AvatarWithPresence key={p.id} user={p} size={48} guildId={GUILD} muted className="mine" ariaLabel="Someone" />)}</Row>
			<Row>
				<AvatarWithPresence user={moving} size={48} speaking={speaking} deafened />
				<AvatarWithPresence user={still} size={24} speaking={speaking} muted deafened />
				<AvatarWithPresence user={member} size={80} speaking={speaking} guildId={GUILD} />
			</Row>
			<Toggle id="speak" flip={setSpeaking} />
		</>
	);
});
later('avatars/mock', () => (
	<Row>
		<SVGMasks />
		<MockAvatar size={12} />
		<MockAvatar size={40} status="online" className="mine" data-flx="own" />
		<MockAvatar size={40} status="offline" showOffline={false} isClickable />
		<MockAvatar size={40} status="idle" isTyping userTag="User 1" isClickable id="x" />
		<MockAvatar size={80} status="online" isMobileStatus disableStatusTooltip avatarUrl="/media/avatars/x/given.webp" hoverAvatarUrl="/media/avatars/x/a_given.webp" shouldPlayAnimated />
	</Row>
));
later('avatars/stack', () => (
	<>
		<SVGMasks />
		<Row><AvatarStack users={people} /><AvatarStack users={people} guildId={GUILD} size={40} maxVisible={8} /><AvatarStack users={[still, still, moving]} showTooltips={false} className="mine" overlap={-4} /></Row>
		<Row>
			<AvatarStack users={people} enableProfileModal={false} maxVisible={2} remainingContent={<b>more</b>} />
			<AvatarStack users={[plain, still]} enableProfileModal={false} showTooltips={false} />
			<AvatarStack users={people} maxVisible={6} size={16} renderAvatar={(user, size, index) => (index === 1 ? null : <i>{user.username} {size}</i>)} onUserContextMenu={(e, user, index) => { e.preventDefault(); log('menu', user.username, index); }} />
			<AvatarStack users={[]} /><AvatarStack />
		</Row>
		<Row>
			<AvatarStack size={32} maxVisible={3}>{[1, 2, 3, 4, 5].map((i) => <MockAvatar key={i} size={32} userTag={`User ${i}`} />)}</AvatarStack>
			<AvatarStack size={12} maxVisible={5}>{[1, 2].map((i) => <MockAvatar key={i} size={12} />)}<b>x</b>{null}{false}</AvatarStack>
		</Row>
	</>
));
scene('avatars/guild-icon', () => {
	useStores();
	const [icon, setIcon] = useState<string | null>('still');
	return (
		<>
			<Row>
				<GuildIcon id="7" name="Home of all" icon={icon} />
				<GuildIcon id="7" name="Tom's Diner & Co" icon={null} sizePx={48} className="mine" />
				<GuildIcon id="7" name="" icon={null} sizePx={32} containerProps={{'data-flx': 'own', 'aria-hidden': true, 'data-jump-link-guild-icon': ''}} />
				<GuildIcon id="7" name="Moves" icon="a_moving" sizePx={64} containerProps={{'data-flx': 'moves'}} />
				<GuildIcon id="7" name="Lost" icon="lost" sizePx={64} />
			</Row>
			<Row>{['The Commons', 'WWW WWW WWW', 'a-b c_d', 'Æblegrød', '👨‍👩‍👧 family', '日本 語', 'one two three four five six seven', '   '].map((name) => <GuildIcon key={name} id="7" name={name} icon={null} sizePx={48} />)}</Row>
			<GuildAcronym name="Bare" className="mine" /><GuildAcronym name="Bare too" data-flx="own" />
			{['still', 'other', 'a_moving', 'lost'].map((to) => <button type="button" id={to} key={to} onClick={() => setIcon(to)}>{to}</button>)}
			<button type="button" id="none" onClick={() => setIcon(null)}>none</button>
		</>
	);
});
scene('avatars/mentions', () => {
	const [count, setCount] = useState(0);
	return (
		<>
			<Row>{[0, 1, 9, 10, 99, 100, 999, 1000, 1500, 25000, 1234567].map((n) => <span key={n}><MentionBadge mentionCount={n} /> <MentionBadge mentionCount={n} size="small" /></span>)}</Row>
			<Row><MentionBadgeAnimated mentionCount={count} /><MentionBadgeAnimated mentionCount={count} size="small" /><MentionBadgeAnimated mentionCount={5} /><MentionBadgeAnimated mentionCount={Math.max(0, 5 - count)} /></Row>
			{[0, 1, 5, 200].map((n) => <button type="button" id={`n${n}`} key={n} onClick={() => setCount(n)}>{n}</button>)}
		</>
	);
});
