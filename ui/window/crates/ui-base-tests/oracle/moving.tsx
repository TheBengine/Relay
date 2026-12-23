// The scenes of crates/ui-base-tests/src/moving.rs with the original framer-motion.
import {AnimeButton, AnimePresence, AnimeSpan, createAnimeFlxElement} from '@app/features/ui/motion/AnimeElement';
import {animate as anime} from 'animejs';
import {AnimatePresence, animate, motion, useIsPresent, useMotionValue, useTransform} from 'framer-motion';
import {useEffect, useLayoutEffect, useRef, useState} from 'react';
import {createRoot, type Root} from 'react-dom/client';
import {flushSync} from 'react-dom';

const log: string[] = [];
export const take_log = () => log.splice(0).join(' ');
const ease = [0.22, 1, 0.36, 1] as const;
const box = {width: 60, height: 40, background: '#334'};
const spring = {type: 'spring', stiffness: 400, damping: 25, mass: 0.8} as const;

function useStep() {
	const [step, set] = useState(0);
	useEffect(() => {
		const go = (e: Event) => set((e as CustomEvent).detail);
		window.addEventListener('go', go);
		return () => window.removeEventListener('go', go);
	}, []);
	return step;
}
function Gone() { log.push(useIsPresent() ? 'here' : 'leaving'); return null; }

const Badge = createAnimeFlxElement('flx-ui-mention-badge-surface' as never) as any;
const Folder = createAnimeFlxElement('flx-app-guild-folder-guilds' as never) as any;
const Plain = createAnimeFlxElement('flx-plain' as never) as any;
const shut = {opacity: 0, translateY: '-0.5rem', height: 0};
const low = {opacity: 0, translateY: 12, scale: 0.96};

const mark = (s: number) => <div style={{position: 'relative', width: 306, height: 40}}><motion.div data-k="a" layout transition={{type: 'spring', stiffness: 500, damping: 35}} style={{position: 'absolute', top: '3px', height: '30px', background: '#334', width: `calc((100% - 6px) / ${s === 3 ? 2 : 3})`, insetInlineStart: `calc(3px + (100% - 6px) * ${s % 3} / 3)`}} /></div>;

const scenes: Record<string, () => React.ReactNode> = {
	tween: () => <motion.div data-k="a" style={box} initial={{opacity: 0, y: 12}} animate={{opacity: 1, y: 0}} transition={{duration: 0.25, ease}} onAnimationStart={() => log.push('start')} onAnimationComplete={() => log.push('done')} />,
	spring: () => { const s = useStep(); return <motion.div data-k="a" style={box} initial={false} animate={{x: s === 1 ? 200 : 0, opacity: s === 1 ? 0.2 : 1, scale: s === 1 ? 1.5 : 1}} transition={spring} />; },
	chosen: () => { const s = useStep(); return <motion.div data-k="a" style={box} initial={false} animate={{x: s === 1 ? 200 : 0, opacity: s === 1 ? 0.2 : 1, scale: s === 1 ? 0 : 1, width: s === 1 ? 160 : 60, rotate: s === 1 ? 90 : 0}} />; },
	of: () => { const s = useStep(); return <motion.div data-k="a" style={box} initial={false} animate={{x: s === 1 ? 200 : 0, opacity: s === 1 ? 0.2 : 1, backgroundColor: s === 1 ? '#ff0000' : 'rgba(0, 0, 255, 0.5)', borderRadius: s === 1 ? '30%' : '50%'}} transition={{duration: 0.2, delay: 0.05, opacity: {duration: 0.4, ease: 'linear'}}} />; },
	frames: () => <><motion.div data-k="a" style={box} animate={{x: ['-100%', '333%']}} transition={{duration: 0.4, ease: 'easeInOut', repeat: Infinity}} /><motion.div data-k="b" style={box} animate={{opacity: [1, 0.3, 0.8]}} transition={{duration: 0.3, times: [0, 0.2, 1], repeat: 1, repeatType: 'reverse'}} /><motion.div data-k="c" style={box} animate={{scale: [1, 2, 1], y: [0, 10, 0]}} /></>,
	height: () => { const s = useStep(); return <motion.div data-k="a" style={{overflow: 'hidden'}} initial={false} animate={s === 1 ? {height: 0, opacity: 0} : {height: 'auto', opacity: 1}} transition={{duration: 0.25, ease: 'easeOut'}}><div style={{height: 130}} /></motion.div>; },
	presence: () => { const s = useStep(); return <AnimatePresence initial={false} onExitComplete={() => log.push('gone')}>{s !== 1 && <motion.div key="a" data-k="a" style={{overflow: 'hidden'}} initial={{height: 0, opacity: 0}} animate={{height: 'auto', opacity: 1}} exit={{height: 0, opacity: 0}} transition={{duration: 0.2, ease: 'easeOut'}}><Gone /><div style={{height: 90}} /></motion.div>}<motion.p key="b" data-k="b">b</motion.p></AnimatePresence>; },
	wait: () => { const s = useStep(); return <AnimatePresence mode="wait" initial={false} onExitComplete={() => log.push('gone')}><motion.div key={s} data-k={`v${s}`} initial={{opacity: 0, y: 12}} animate={{opacity: 1, y: 0}} exit={{opacity: 0, y: -12}} transition={{duration: 0.15}}>{s}</motion.div></AnimatePresence>; },
	carousel: () => { const s = useStep(); return <AnimatePresence mode="wait" initial={false} custom={s % 2 ? 1 : -1}><motion.div key={s} data-k={`v${s}`} custom={s % 2 ? 1 : -1} variants={{enter: (d: number) => ({opacity: 0, x: 24 * d}), center: {opacity: 1, x: 0, transition: {type: 'spring', stiffness: 520, damping: 42, mass: 0.7}}, exit: (d: number) => ({opacity: 0, x: -24 * d, transition: {duration: 0.08, ease: 'easeIn'}})}} initial="enter" animate="center" exit="exit">{s}</motion.div></AnimatePresence>; },
	gestures: () => <motion.button data-k="a" style={{...box, position: 'absolute', left: 300, top: 100}} whileHover={{scale: 1.3, opacity: 0.5}} whileTap={{y: 8, scale: 0.9}} transition={{duration: 0.15}} />,
	place: () => { const s = useStep(); return <motion.div data-k="a" style={box} initial={{y: '100%'}} animate={{y: s === 1 ? '-50%' : 0, x: s === 1 ? '50%' : 10, width: s === 1 ? '50%' : 60}} transition={{duration: 0.2}} />; },
	values: () => { const s = useStep(); const x = useMotionValue(0); const half = useTransform(x, (v) => v / 2); const seen = useTransform(x, [0, 200], [1, 0]);
		useEffect(() => { if (!s) return; const c = animate(x, s === 1 ? 200 : 0, {type: 'spring', stiffness: 300, damping: 20, onComplete: () => log.push('done')}); return () => c.stop(); }, [s]);
		return <><motion.div data-k="a" style={{...box, x, opacity: seen}} /><motion.div data-k="b" style={{...box, x: half, scale: s === 1 ? 1.02 : 1}} /></>; },
	list: () => { const s = useStep(); return <AnimatePresence>{(s === 1 ? ['b', 'd', 'c'] : ['a', 'b', 'c']).map((k) => <motion.div key={k} data-k={k} initial={{opacity: 0, scale: 0.5}} animate={{opacity: 1, scale: 1}} exit={{opacity: 0, scale: 0}} transition={{duration: k === 'a' ? 0.3 : 0.1}}>{k}</motion.div>)}</AnimatePresence>; },
	tabs: () => mark(useStep()),
	'tabs around': () => { const s = useStep(); return <motion.div data-k="o" initial={{scale: 0.5}} animate={{scale: 1}} style={{width: 400}} transition={{duration: 0.6, ease: 'linear'}}>{mark(s)}</motion.div>; },
	tiles: () => { const keys = useStep() === 1 ? ['c', 'a', 'b'] : ['a', 'b', 'c']; return <div style={{display: 'flex'}}>{keys.map((k) => <motion.li key={k} data-k={k} layout="position" transition={{duration: 0.18, ease: 'easeOut'}} style={{width: k === keys[0] ? 90 : 60, height: 30, flex: 'none', display: 'block'}}>{k}</motion.li>)}</div>; },
	row: () => { const s = useStep(); const keys = s === 1 ? ['a', 'b', 'c'] : s === 2 ? ['b', 'c'] : ['a', 'b']; return <div style={{display: 'flex', justifyContent: 'center', gap: 10}}><AnimatePresence initial={false}>{keys.map((k) => <motion.button key={k} data-k={k} layout style={box} initial={{opacity: 0, scale: 0.75}} animate={{opacity: 1, scale: 1}} exit={{opacity: 0, scale: 0.1}} transition={{type: 'spring', stiffness: 500, damping: 30}}>{k}</motion.button>)}</AnimatePresence></div>; },
	grows: () => { const on = useStep() === 1; return <motion.div data-k="a" layout style={{width: on ? 200 : 60, height: 40, marginLeft: on ? 50 : 0}} />; },
	badge: () => { const s = useStep(); return <AnimePresence enterOnMount={false}>{s !== 1 && <Badge data-k="a" className="mine" from={{opacity: 0, scale: 0}} to={{opacity: 1, scale: 1}} leave={false} tween={{type: 'spring', stiffness: 500, damping: 22}}>{s}</Badge>}</AnimePresence>; },
	folder: () => { const s = useStep(); return <AnimePresence>{s !== 1 && <Folder key="a" data-k="a" from={shut} to={{opacity: 1, translateY: '0rem', height: 'auto'}} leave={shut} tween={{duration: 0.2, ease: [0.25, 0.1, 0.25, 1]}}><div style={{height: 70}} /></Folder>}<AnimeSpan key="b" data-k="b">b</AnimeSpan></AnimePresence>; },
	bar: () => { const on = useStep() === 1; return <><AnimeSpan data-k="a" style={{display: 'block', width: '4px'}} from={false} tween={{duration: 0.2, ease: 'easeOut'}} to={{opacity: 1, height: on ? '2.5rem' : '0.5rem'}} /><Plain data-k="b" style={{display: 'block', ...box, width: '60px', height: '40px'}} from={{borderRadius: '10px'}} to={{borderRadius: on ? '30%' : '50%', rotate: on ? 90 : 0}} tween={{duration: 0.15, delay: 0.05, rotate: {duration: 0.3, ease: 'linear'}}} /><Plain data-k="c" style={{display: 'block', ...box, width: '60px', height: '40px'}} from={false} to={{translateX: on ? 40 : 0}} /></>; },
	pill: () => { const s = useStep(); return <AnimePresence>{s !== 1 && <AnimeButton key="a" data-k="a" style={{display: 'block', ...box, width: '60px', height: '40px', position: 'absolute', left: '300px', top: '100px'}} from={low} to={{opacity: 1, translateY: 0, scale: 1}} leave={{...low, tween: {duration: 0.16, ease: 'inOut(2)'}}} tween={{duration: 0.18, ease: 'out(3)'}} hover={{scale: 1.3}} press={{translateY: 8}} />}</AnimePresence>; },
	surface: () => { const s = useStep(); const a = useRef<HTMLDivElement>(null), b = useRef<HTMLDivElement>(null);
		useLayoutEffect(() => { if (!s) { a.current!.style.opacity = '1'; a.current!.style.transform = 'translateY(0px) scale(1)'; return; }
			const all = [anime(a.current!, {opacity: [0, 1], translateY: [14, 0], scale: [0.985, 1], duration: 240, ease: 'out(4)'}), anime(b.current!, {opacity: [0, 1], translateY: [8, 0], duration: 180, ease: 'out(3)', onComplete: () => { log.push('done'); }})];
			return () => { for (const one of all) one.revert(); }; }, [s]);
		return <><div ref={a} data-k="a" style={box} /><div ref={b} data-k="b">b</div></>; },
};
let root: Root | null = null;
export const show = (name: string, into: Element) => { const Scene = scenes[name]; root = createRoot(into); flushSync(() => root!.render(<Scene />)); };
export const clear = () => { root?.unmount(); root = null; };
