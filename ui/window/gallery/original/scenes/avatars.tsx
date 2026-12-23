// SPDX-License-Identifier: AGPL-3.0-or-later
import {BaseAvatar} from '@app/features/ui/components/BaseAvatar';
import {StatusIndicator} from '@app/features/ui/components/StatusIndicator';
import {SVGMasks} from '@app/features/ui/components/SVGMasks';
import {CrownIcon} from '@phosphor-icons/react';
import {useState} from 'react';
import {log, scene} from '../scene';

const picture = (a: string, b: string) =>
	`data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><path fill="${a}" d="M0 0h64v64H0z"/><circle cx="24" cy="24" r="20" fill="${b}"/></svg>`)}`;
const ANN = picture('teal', 'gold');
const BOB = picture('crimson', 'white');
const BROKEN = 'data:image/png;base64,AAAA';
const SIZES = [16, 20, 24, 32, 36, 40, 44, 48, 56, 80, 120];
const ODD = [12, 18, 28, 64, 100, 140];
const STATUSES = ['online', 'idle', 'dnd', 'offline', 'invisible', 'strange'];
const Row = ({children}: {children: React.ReactNode}) => <div style={{display: 'flex', gap: 8, alignItems: 'center', marginBottom: 6}}>{children}</div>;

scene('avatars/masks', () => <SVGMasks />);
scene('avatars/status-indicator', () => (
	<>
		<SVGMasks />
		{STATUSES.map((s) => <StatusIndicator key={s} status={s} />)}
		<StatusIndicator status="idle" size={40} className="mine" />
		<StatusIndicator status="dnd" size={24} appearance="monochrome" />
		<StatusIndicator status="online" size={24} appearance="monochrome" monochromeColor="orange" />
	</>
));
scene('avatars/sizes', () => (
	<>
		<SVGMasks />
		{[SIZES, ODD].map((sizes, i) => (
			<div key={i}>
				<Row>{sizes.map((s) => <BaseAvatar key={s} size={s} avatarUrl={ANN} />)}</Row>
				<Row>{sizes.map((s) => <BaseAvatar key={s} size={s} avatarUrl={ANN} status="online" />)}</Row>
			</div>
		))}
	</>
));
scene('avatars/sizes-typing', () => (
	<>
		<SVGMasks />
		{[SIZES, ODD].map((sizes, i) => (
			<div key={i}>
				<Row>{sizes.map((s) => <BaseAvatar key={s} size={s} avatarUrl={ANN} status="online" isTyping />)}</Row>
				<Row>{sizes.map((s) => <BaseAvatar key={s} size={s} avatarUrl={ANN} status="online" isMobileStatus />)}</Row>
			</div>
		))}
	</>
));
scene('avatars/statuses', () => (
	<>
		<SVGMasks />
		{[{}, {showOffline: false}, {isMobileStatus: true}, {animateStatusCutout: true}, {isTyping: true}, {isTyping: true, animateStatusCutout: true}, {disableStatusTooltip: true}].map((more, i) => (
			<Row key={i}>
				{STATUSES.map((s) => <BaseAvatar key={s} size={48} avatarUrl={ANN} status={s} {...more} />)}
				<BaseAvatar size={48} avatarUrl={ANN} status={null} {...more} />
				<BaseAvatar size={50} avatarUrl={ANN} status="idle" {...more} />
			</Row>
		))}
	</>
));
scene('avatars/labels', () => (
	<>
		<SVGMasks />
		<BaseAvatar size={40} avatarUrl={ANN} isClickable />
		<BaseAvatar size={40} avatarUrl={ANN} isClickable userTag="ann#0001" />
		<BaseAvatar size={40} avatarUrl={ANN} isClickable userTag="ann#0001" status="dnd" statusLabel="Busy" className="mine too" data-flx="own" data-flx-user-id="7" />
		<BaseAvatar size={40} avatarUrl={ANN} userTag="ann" statusLabel="" status="idle" />
		<BaseAvatar size={40} avatarUrl={ANN} isTyping />
		<BaseAvatar size={40} avatarUrl="" status="online" showSkeleton />
	</>
));
scene('avatars/badges', () => (
	<>
		<SVGMasks />
		{[16, 32, 40, 80, 90].map((s) => (
			<Row key={s}>
				<BaseAvatar size={s} avatarUrl={ANN} customStatusBadge={<CrownIcon weight="fill" />} customStatusBadgeColor="gold" customStatusBadgeLabel="Owner" />
				<BaseAvatar size={s} avatarUrl={ANN} status="idle" customStatusBadge={<CrownIcon />} />
				<BaseAvatar size={s} avatarUrl={ANN} status="online" isMobileStatus customStatusBadge="x" customStatusBadgeScale={2} customStatusBadgeMaskId="flx-mask-presence-dnd" />
				<BaseAvatar size={s} avatarUrl={ANN} customStatusBadge="x" customStatusBadgeScale={0.2} customStatusBadgeMaxSizeRatio={0.3} customStatusBadgeCutoutPaddingScale={3} animateStatusCutout />
				<BaseAvatar size={s} avatarUrl={ANN} customStatusBadge="x" customStatusBadgeScale={Number.NaN} customStatusBadgeCutoutPaddingScale={Number.POSITIVE_INFINITY} customStatusBadgeMaxSizeRatio={-1} />
				<BaseAvatar size={s} avatarUrl={ANN} customStatusBadge="x" isTyping />
			</Row>
		))}
	</>
));
scene('avatars/cutout-moves', () => {
	const [status, setStatus] = useState<string | null>('online');
	const [typing, setTyping] = useState(false);
	const [mobile, setMobile] = useState(false);
	return (
		<>
			<SVGMasks />
			{[32, 50, 80].map((s) => <BaseAvatar key={s} size={s} avatarUrl={ANN} status={status} isTyping={typing} isMobileStatus={mobile} animateStatusCutout showOffline={false} />)}
			<button type="button" id="typing" onClick={() => setTyping((t) => !t)}>typing</button>
			<button type="button" id="mobile" onClick={() => setMobile((t) => !t)}>mobile</button>
			<button type="button" id="idle" onClick={() => setStatus('idle')}>idle</button>
			<button type="button" id="offline" onClick={() => setStatus('offline')}>offline</button>
			<button type="button" id="none" onClick={() => setStatus(null)}>none</button>
		</>
	);
});
const LOADS: Record<string, string> = {ann: ANN, bob: BOB, broken: BROKEN, none: '', late: '/pictures/late.svg', later: '/pictures/later.svg', heals: '/pictures/heals.svg'};
scene('avatars/loading', () => {
	const [url, setUrl] = useState('');
	const [shown, setShown] = useState(true);
	const name = Object.keys(LOADS).find((k) => LOADS[k] === url);
	return (
		<>
			<SVGMasks />
			{Object.keys(LOADS).map((k) => <button type="button" key={k} id={k} onClick={() => setUrl(LOADS[k])}>{k}</button>)}
			<button type="button" id="toggle" onClick={() => setShown((s) => !s)}>toggle</button>
			{shown && <BaseAvatar size={80} avatarUrl={url} status="online" showSkeleton onImageLoaded={(u) => log('loaded', Object.keys(LOADS).find((k) => LOADS[k] === u))} />}
			{shown && <BaseAvatar size={40} avatarUrl={url} />}
			{name}
		</>
	);
});
scene('avatars/hover-picture', () => {
	const [play, setPlay] = useState(false);
	const [force, setForce] = useState(false);
	return (
		<>
			<SVGMasks />
			<BaseAvatar size={80} avatarUrl={ANN} hoverAvatarUrl={BOB} shouldPlayAnimated={play} forceAnimatedPlayback={force} showSkeleton isClickable userTag="x" />
			<BaseAvatar size={80} avatarUrl={ANN} hoverAvatarUrl="" shouldPlayAnimated />
			<button type="button" id="play" onClick={() => setPlay((s) => !s)}>play</button>
			<button type="button" id="force" onClick={() => setForce((s) => !s)}>force</button>
		</>
	);
});
