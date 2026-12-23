// The original libraries and hooks, used as src/dragging.rs uses the new ones.
import {DndContext} from '@app/features/app/components/layout/DndContext';
import {isKeyboardDragActive} from '@app/features/app/components/layout/dnd/KeyboardDragMode';
import {useDragTargetRect} from '@app/features/app/components/layout/dnd/useDragTargetRect';
import {useStaleDragRecovery} from '@app/features/app/components/layout/dnd/useStaleDragRecovery';
import {resolveVerticalDropZone} from '@app/features/ui/dnd/DropGeometry';
import {useDragAutoScroll} from '@app/features/ui/hooks/useDragAutoScroll';
import {type ReactNode, useCallback, useEffect, useRef, useState} from 'react';
import {type DragDropMonitor, DndProvider, type DragSourceMonitor, type DropTargetMonitor, useDrag, useDragLayer, useDrop} from 'react-dnd';
import {getEmptyImage, HTML5Backend} from 'react-dnd-html5-backend';
import {flushSync} from 'react-dom';
import {createRoot, type Root} from 'react-dom/client';

import {pages as panes} from './dragging_panes';
import {pages as popouts} from './dragging_popouts';
import {log, take_log} from './log';

export {take_log};
export {numbers} from './dragging_panes';
let root: Root | undefined;
export const show = (name: keyof typeof pages, into: Element) => {
	root = createRoot(into);
	flushSync(() => root!.render(pages[name]()));
};
export const clear = () => root?.unmount();

const at = (offset: {x: number; y: number} | null) => (offset ? `${offset.x},${offset.y}` : '-');
/** Everything a monitor can be asked. */
const all = (m: Pick<DragDropMonitor, 'getItemType' | 'getItem' | 'didDrop' | 'getDropResult' | 'getClientOffset' | 'getInitialClientOffset' | 'getInitialSourceClientOffset' | 'getSourceClientOffset' | 'getDifferenceFromInitialOffset'>) => {
	const result = m.getDropResult() as {dropEffect?: string; on?: string} | null;
	return [String(m.getItemType() ?? '-'), (m.getItem() as Thing | null)?.id ?? '-', m.didDrop(), result ? `${result.dropEffect ?? '-'}:${result.on ?? '-'}` : '-',
		at(m.getClientOffset()), at(m.getInitialClientOffset()), at(m.getInitialSourceClientOffset()), at(m.getSourceClientOffset()), at(m.getDifferenceFromInitialOffset())].join(' ');
};
const target = (m: DropTargetMonitor) => `over=${m.isOver()} shallow=${m.isOver({shallow: true})} can=${m.canDrop()} ${all(m)}`;
const source = (m: DragSourceMonitor) => `dragging=${m.isDragging()} can=${m.canDrag()} ${all(m)}`;

interface Thing { id: string }
interface BoxProps { id: string; kind?: string; accept?: string | Array<string>; locked?: boolean; refuse?: string; silent?: boolean; preview?: 'none' | 'empty' | 'late'; children?: ReactNode; gone?: () => void; tag?: string }

const Box = ({id, kind = 'box', accept = 'box', locked = false, refuse, silent = false, preview: how = 'none', children, gone, tag}: BoxProps) => {
	const [hovers, setHovers] = useState(0);
	const [state, dragRef, preview] = useDrag(
		() => ({
			type: kind,
			item: (m: DragSourceMonitor): Thing => (log(`begin ${id} ${source(m)}`), gone && setTimeout(gone, 50), {id}),
			canDrag: () => (log(`canDrag ${id}`), !locked),
			end: (item: Thing, m: DragSourceMonitor) => log(`end ${id} ${item.id} ${m.isDragging()} ${all(m)}`),
			collect: (m: DragSourceMonitor) => ({dragging: m.isDragging(), type: m.getItemType()}),
		}),
		[id, kind, locked, gone],
	);
	const [over, dropRef] = useDrop(
		() => ({
			accept,
			canDrop: (item: Thing) => item.id !== refuse,
			hover: (item: Thing, m: DropTargetMonitor) => (log(`hover ${id} ${item.id} ${hovers} ${target(m)}`), setHovers((n) => (n + 1) % 3)),
			drop: (item: Thing, m: DropTargetMonitor) => (log(`drop ${id} ${item.id} ${target(m)}`), silent ? undefined : {on: id}),
			collect: (m: DropTargetMonitor) => ({over: m.isOver(), shallow: m.isOver({shallow: true}), can: m.canDrop()}),
		}),
		[id, refuse, silent, hovers],
	);
	log(`render ${id} ${state.dragging} ${String(state.type ?? '-')} ${over.over} ${over.shallow} ${over.can} ${hovers}`);
	useEffect(() => {
		if (how !== 'none') preview(getEmptyImage(), {captureDraggingState: how === 'empty'});
	}, [preview, how]);
	const ref = useCallback((node: HTMLElement | null) => { dragRef(dropRef(node)); }, [dragRef, dropRef]);
	return (
		<div ref={ref} id={id} className="box" data-dnd-name={tag} data-state={`${state.dragging} ${over.shallow}`} style={{padding: '10px', margin: '4px', minHeight: '20px', width: children ? '400px' : '200px', background: '#ddd'}}>
			{id}
			{children}
		</div>
	);
};

const Layer = () => {
	const seen = useDragLayer((m) => [m.isDragging(), m.isSourcePublic(), all(m)].join(' '));
	useEffect(() => log(`layer ${seen}`), [seen]);
	return null;
};
const Boxes = () => (
	<>
		<Layer />
		<Box id="outer" kind="group" silent>
			<Box id="a" />
			<Box id="b" preview="empty" />
			<Box id="c" refuse="a" preview="late" />
		</Box>
		<Box id="locked" locked />
		<Box id="other" kind="card" accept={['card', 'box']} tag="Other place" />
		<a href="#there" id="link" draggable="true">link</a>
	</>
);
const Going = () => {
	const [here, setHere] = useState(true);
	const gone = useCallback(() => setHere(false), []);
	return <><Layer />{here && <Box id="going" gone={gone} />}<Box id="stays" /></>;
};
const Files = () => {
	const [over, dropRef] = useDrop(() => ({
		accept: '__NATIVE_FILE__',
		drop: (item: {files: Array<File>}, m: DropTargetMonitor) => log(`files ${item.files.map((file) => file.name)} ${m.getClientOffset()?.x}`),
		collect: (m) => m.isOver(),
	}), []);
	return <><Layer /><div id="files" ref={(node) => void dropRef(node)} data-over={String(over)} style={{height: '200px'}}>files</div></>;
};
const Row = ({n}: {n: number}) => {
	const node = useRef<HTMLDivElement>(null);
	const rect = useDragTargetRect(node);
	const [, dropRef] = useDrop(() => ({accept: 'box', hover: (_: Thing, m: DropTargetMonitor) => {
		const [box, at] = [rect(), m.getClientOffset()];
		if (box && at) log(`row ${n} ${Math.round(box.top)} ${resolveVerticalDropZone(at, box, 0.25)} ${resolveVerticalDropZone(at, box, 0.5)}`);
	}}), [n]);
	const ref = useCallback((e: HTMLDivElement | null) => { node.current = e; dropRef(e); }, [dropRef]);
	return <div ref={ref} id={`row${n}`} style={{height: '40px', width: '150px', flex: 'none'}}>{n}</div>;
};
const Scrolling = ({axis}: {axis: 'vertical' | 'horizontal'}) => {
	const node = useRef<HTMLDivElement>(null);
	const dragging = useDragLayer((m) => m.isDragging());
	useDragAutoScroll({active: dragging, axis, getScrollElement: useCallback(() => node.current, [])});
	useStaleDragRecovery(dragging);
	return <><Box id="a" /><div id="scroll" ref={node} style={{height: '300px', width: '300px', overflow: 'auto', display: axis === 'horizontal' ? 'flex' : undefined}}>{Array.from({length: 30}, (_, n) => <Row key={n} n={n} />)}</div></>;
};

const pages = {
	...panes,
	...popouts,
	scroll_down: () => <DndContext><Scrolling axis="vertical" /></DndContext>,
	scroll_across: () => <DndContext><Scrolling axis="horizontal" /></DndContext>,
	mouse: () => <DndContext><Boxes /></DndContext>,
	keyboard: () => <DndContext><Boxes /></DndContext>,
	going: () => <DndContext><Going /></DndContext>,
	files: () => <DndContext><Files /></DndContext>,
	only_html5: () => <DndProvider backend={HTML5Backend}><Boxes /></DndProvider>,
};
export const keyboard_active = () => isKeyboardDragActive();
