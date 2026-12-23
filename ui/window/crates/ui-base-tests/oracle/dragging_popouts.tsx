// The original popout windows, used as src/dragging/popouts.rs uses the new ones.
import {usePortalHost} from '@app/features/ui/overlay/PortalHostContext';
import {PopoutWindow} from '@app/features/ui/popout_window/PopoutWindow';
import {createContext, useContext, useEffect, useState} from 'react';
import {createPortal} from 'react-dom';
import {log} from './log';

const Word = createContext('none');
const Inside = () => {
	const [count, setCount] = useState(0);
	const [text, setText] = useState('');
	const [over, setOver] = useState(false);
	const word = useContext(Word);
	const host = usePortalHost();
	useEffect(() => (log('inside'), () => log('gone')), []);
	return (
		<>
			<button type="button" id="inner" onClickCapture={() => log('capture')} onClick={() => (log('inner'), setCount((n) => n + 1))} onMouseEnter={() => (log('enter'), setOver(true))} onMouseLeave={() => (log('leave'), setOver(false))}
				onFocus={() => log('focus')} onBlur={() => log('blur')}>{word} {count} {String(over)}</button>
			<input id="field" value={text} onChange={(e) => setText(e.target.value.toUpperCase())} onKeyDown={(e) => log(`key ${e.key}`)} />
			<input id="fixed" value="fixed" onChange={() => log('refused')} />
			<div id="scrolls" onWheel={() => log('wheel')} onScroll={() => log('scroll')} style={{height: '40px', overflow: 'auto'}}><div style={{height: '400px'}}>long</div></div>
			{over && host && createPortal(<b id="above">above</b>, host)}
			{count > 2 && <button type="button" id="late" onDoubleClick={() => log('double')} onPointerDown={() => log('down')}>late</button>}
		</>
	);
};
const Popping = ({restores}: {restores: boolean}) => {
	const [generation, setGeneration] = useState(0);
	const [title, setTitle] = useState('First');
	const [pinned, setPinned] = useState(false);
	return (
		<div onClick={() => log('outside')} onKeyDown={() => log('key outside')}>
			<button type="button" id="open" onClick={() => setGeneration((n) => n + 1)}>open</button>
			<button type="button" id="title" onClick={() => setTitle('Second')}>title</button>
			<Word.Provider value={title}>
				{generation > 0 && (
					<PopoutWindow windowKey="popped" windowGeneration={generation} title={title} width={420} height={320} isAlwaysOnTop={pinned}
						onToggleAlwaysOnTop={restores ? () => setPinned((on) => !on) : undefined} onRestore={restores ? () => (log('restore'), setGeneration(0)) : undefined}
						onClosed={(generation, reason) => (log(`closed ${generation} ${reason}`), setGeneration(0))} onWindowOpened={(_, generation) => log(`opened ${generation}`)}
						stylesheetExclude={(node) => node.id === 'mine'}>
						<Inside />
					</PopoutWindow>
				)}
			</Word.Provider>
		</div>
	);
};
export const pages = {popout: () => <Popping restores={false} />, popout_titlebar: () => <Popping restores />};
