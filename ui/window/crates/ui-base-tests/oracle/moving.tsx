// The scenes of crates/ui-base-tests/src/moving.rs with the original framer-motion.
import {AnimatePresence, animate, motion, useIsPresent, useMotionValue, useTransform} from 'framer-motion';
import {useEffect, useState} from 'react';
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
};
let root: Root | null = null;
export const show = (name: string, into: Element) => { const Scene = scenes[name]; root = createRoot(into); flushSync(() => root!.render(<Scene />)); };
export const clear = () => { root?.unmount(); root = null; };
