// The original panes, used as src/dragging/panes.rs uses the new ones.
import {SidebarResizeHandle} from '@app/features/app/components/layout/SidebarResizeHandle';
import {FloatingPaneResizeHandles} from '@app/features/ui/floating_pane';
import * as math from '@app/features/ui/floating_pane/FloatingPaneMath';
import {useResizablePane} from '@app/features/ui/hooks/useResizablePane';
import {type PopoutResizePositionController, PopoutResizePositionContext} from '@app/features/ui/popover/PopoutResizePositionContext';
import {ResizablePaneHandles} from '@app/features/ui/resizable_pane/ResizablePaneHandles';
import {SidePanelResizeHandle} from '@app/features/ui/resizable_pane/SidePanelResizeHandle';
import SidebarWidth from '@app/features/ui/state/SidebarWidth';
import {observer} from 'mobx-react-lite';
import {useCallback, useRef, useState} from 'react';
import {log} from './log';

const labels = Object.fromEntries(math.ALL_RESIZE_EDGES.map((edge) => [edge, `Pull ${edge}`])) as never;
const Pane = ({snap}: {snap: boolean}) => {
	const node = useRef<HTMLDivElement>(null);
	const pane = useResizablePane(node, {
		storageKey: 'pane', defaultSize: {width: 300, height: 200}, minSize: {width: 120, height: 90}, widthSnap: snap ? {step: 40, offset: 13} : null,
		viewportPadding: 16, resizingClassName: 'is-resizing', cursorProperty: '--pane-cursor',
	});
	return (
		<>
			<div ref={node} id="pane" data-edge={pane.resizeEdge ?? 'none'} style={{position: 'absolute', left: '400px', top: '250px', boxSizing: 'border-box', width: `${pane.size.width}px`, height: `${pane.size.height}px`}}>
				<ResizablePaneHandles getHandleProps={pane.getHandleProps} labels={labels} />
			</div>
			<button type="button" id="reset" onClick={pane.resetSize}>reset</button>
		</>
	);
};
const controller = (placement?: string) => ({
	placement,
	begin: () => (log('begin'), {updateOffset: ({x, y}: math.Point) => log(`move ${x} ${y}`), finish: ({x, y}: math.Point) => log(`finish ${x} ${y}`)}),
}) as PopoutResizePositionController;
const all = controller(), hanging = controller('bottom-end');

const Floating = () => {
	const [corner, setCorner] = useState<math.Corner>('top-left');
	return (
		<div id="floating" style={{position: 'absolute', left: '100px', top: '100px', width: '300px', height: '200px'}} onDoubleClick={() => log('outside')}>
			<FloatingPaneResizeHandles label="Resize" gripCorner={corner} createResizeHandler={useCallback((edge: math.ResizeEdge) => (e: React.PointerEvent) => log(`start ${edge} ${e.clientX}`), [])}
				onGripKeyDown={(e) => log(`key ${e.key}`)} onGripDoubleClick={() => (log('double'), setCorner('bottom-right'))} />
		</div>
	);
};
const Side = () => {
	const [width, setWidth] = useState(300);
	return (
		<div style={{position: 'absolute', right: '0', top: '0', height: '300px', maxWidth: '400px', width: `${width}px`}}>
			<SidePanelResizeHandle width={width} onResize={useCallback((to: number) => (log(`side ${to}`), setWidth(to)), [])} data-flx="test.side" />
		</div>
	);
};
const Sidebar = observer(() => (
	<div id="frame" data-css={SidebarWidth.cssValue ?? 'none'} style={{position: 'relative', height: '300px', width: `${SidebarWidth.width ?? 270}px`}}><SidebarResizeHandle /></div>
));

export const pages = {
	pane: () => <PopoutResizePositionContext.Provider value={all}><Pane snap={false} /></PopoutResizePositionContext.Provider>,
	pane_snaps: () => <PopoutResizePositionContext.Provider value={hanging}><Pane snap /></PopoutResizePositionContext.Provider>,
	pane_floats: () => <Floating />,
	pane_side: () => <Side />,
	pane_sidebar: () => <Sidebar />,
};

const corners: Array<math.Corner> = ['top-left', 'top-right', 'bottom-right', 'bottom-left'];
/** Everything of FloatingPaneMath for 16 numbers from 0 to 1. */
export const numbers = (n: Array<number>) => {
	const edge = math.ALL_RESIZE_EDGES[Math.floor(n[0] * 8)], viewport = {width: n[1] * 1500, height: n[2] * 900};
	const geometry = {viewport, edgePadding: n[3] * 30, topInset: n[4] * 40, aspectRatio: n[5] * 3, minWidth: n[6] * 300, maxWidth: n[7] * 900};
	const [x, y, width] = [n[8] * 1500 - 200, n[9] * 900 - 100, n[10] * 900], bounds = math.getDragBounds(geometry, width);
	const resized = math.computeResize({edge, startWidth: width, pointerStartX: n[11] * 500, pointerStartY: n[12] * 500, paneStartX: n[13] * 900, paneStartY: n[14] * 500}, x, y, geometry);
	const free = math.computeFreeResize({edge, pointerStartX: n[11] * 500, pointerStartY: n[12] * 500, rect: {x: n[13] * 900, y: n[14] * 500, width, height: n[15] * 500}}, x, y,
		{left: 10, top: 20, right: viewport.width, bottom: viewport.height}, {width: 80, height: 60});
	const corner = math.pickCornerForFling({x, y}, {x: n[11] * 2000 - 1000, y: n[12] * 2000 - 1000}, bounds, {lookaheadSeconds: 0.2, strongVelocity: 700, axisVelocityFloor: 250});
	return [math.clampWidth(width, geometry), bounds.minX, bounds.maxX, bounds.minY, bounds.maxY, resized.width, resized.offset.x, resized.offset.y, free.x, free.y, free.width, free.height,
		corners.indexOf(corner), ...corners.flatMap((corner) => { const at = math.getCornerPoint(corner, bounds); return [at.x, at.y]; })];
};
