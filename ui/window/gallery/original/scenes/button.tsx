// SPDX-License-Identifier: AGPL-3.0-or-later
import {Button} from '@app/features/ui/button/Button';
import {PlusIcon, TrashIcon} from '@phosphor-icons/react';
import {useState} from 'react';
import {log, scene} from '../scene';

scene('button/variants', () => (
	<>
		{(['primary', 'secondary', 'danger', 'inverted', 'inverted-outline', 'ghost'] as const).map((v) => <Button key={v} variant={v}>Save</Button>)}
		<Button small>Small</Button><Button compact>Compact</Button><Button superCompact>Super compact</Button>
		<Button fitContent>Fit</Button><Button fitContainer>Wide</Button><Button matchSkeletonHeight>Tall</Button>
	</>
));
scene('button/states', () => (
	<>
		<Button disabled>Off</Button><Button submitting>Busy</Button><Button recording>Recording</Button>
		<Button square aria-label="Add" icon={<PlusIcon size={18} />} />
		<Button leftIcon={<PlusIcon size={18} />} rightIcon={<TrashIcon size={18} weight="bold" />} className="mine" contentClassName="inner" data-flx="own" type="submit">Both</Button>
	</>
));
scene('button/clicks', () => {
	const [n, setN] = useState(0);
	return (
		<>
			<Button id="a" onClick={() => { log('click'); setN((n) => n + 1); }} onKeyDown={(e) => log('key', e.key)}>Clicked {n}</Button>
			<Button id="b" disabled onClick={() => log('off')}>Off</Button>
			<Button id="c" submitting={n > 2} onClick={() => { log('busy'); setN((n) => n + 1); }}>Busy later</Button>
		</>
	);
});
