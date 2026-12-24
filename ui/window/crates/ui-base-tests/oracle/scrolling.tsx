// The present window's Scroller and ScrollManager, shown as src/scrolling/messages_page.rs shows the new ones.
import {ScrollManager, useScrollManager} from '@app/features/platform/utils/ScrollManager';
import {Scroller} from '@app/features/ui/components/Scroller';
import Dimension from '@app/features/ui/state/Dimension';
import {HooksPage} from './scrolling_hooks';
import {useState} from 'react';
import {flushSync} from 'react-dom';
import {createRoot, type Root} from 'react-dom/client';

let root: Root | undefined;
const g = globalThis as any;
g.lines = [];
export const take_log = () => g.lines.splice(0).join(' ');
export const show = (name: string, into: Element) => {
	root = createRoot(into);
	flushSync(() => root!.render(name === 'hooks' ? <HooksPage /> : <Page />));
};
export const clear = () => root?.unmount();

let manager: ScrollManager | undefined;
let setModel: (model: any) => void;
g.addEventListener('cmd', (event: any) => {
	const [name, ...rest] = event.detail.split(' ');
	const argument = rest.join(' ');
	const m = manager!;
	if (!m) return;
	switch (name) {
		case 'model': g.model = JSON.parse(argument); return flushSync(() => setModel(g.model));
		case 'to': return void (m.ref.current!.getViewportElement()!.scrollTop = Number(argument));
		case 'bottom': return m.scrollSetToBottom(argument === 'smooth');
		case 'focus': return m.focusRequestForMessage(argument);
		case 'more': return m.loadMoreForKeyboardNavigation(argument === 'after');
		case 'back': return m.pageBackward(argument === 'smooth');
		case 'forward': return m.pageForward(argument === 'smooth');
		case 'cancel': return void g.lines.push(`cancel=${m.jumpCancel()}`);
		case 'return': return void g.lines.push(`return=${m.jumpReturnToOrigin()}`);
		case 'edit': return argument === 'on' ? m.editEnter() : m.editExit();
		case 'resized': return m.layoutHandleResized();
		case 'height': return void document.getElementById(`chat-messages-${g.model.channel}-${argument.split(' ')[0]}`)!.style.setProperty('height', argument.split(' ')[1]!);
		case 'keyboard': g.keyboard.keyboardModeEnabled = argument === 'on';
	}
});
export const state = () => {
	const at = Dimension.channelDimensionsFor(g.model.channel);
	return [manager!.lifecycleIsInitialized(), manager!.pinIsAtBottomNow(), manager!.jumpIsActiveNow(), manager!.loadIsInProgress(),
		at ? `${at.scrollTop}/${at.scrollHeight}/${at.offsetHeight}` : 'none'].join(' ');
};

const windowOf = (model: any): any => {
	const all = model.messages.map((m: any, i: number) => ({...m, state: model.sending && i === model.messages.length - 1 ? 'SENDING' : 'SENT'}));
	return {
		channelId: model.channel, ready: model.ready ?? true, loadingMore: !!model.loading, hasMoreBefore: !!model.before, hasMoreAfter: !!model.after, cached: !!model.cached,
		length: all.length, atIndex: (i: number) => all[i], first: () => all[0], last: () => all[all.length - 1], has: (id: string) => all.some((m: any) => m.id === id),
		indexOf: (id: string) => all.findIndex((m: any) => m.id === id), map: (f: any) => all.map(f),
		jumpDestinationId: model.jump ?? null, jumpDestinationOffset: model.offset ?? 0, jumpTicket: model.ticket ?? 0, jumpType: model.instant ? 'INSTANT' : 'ANIMATED', jumpHighlight: !!model.highlight,
		landedAtLiveEdge: !!model.landed, jumpReturnMessageId: model.back ?? null, jumpReturnChannelId: null, jumpReturnGuildId: null,
	};
};

function Page() {
	const [model, set] = useState(g.model);
	setModel = set;
	return <List key={model.channel} model={model} />;
}
function List({model}: {model: any}) {
	const m = useScrollManager({
		messages: windowOf(model), channel: {id: model.channel, type: 0, guildId: '7'} as any, compact: false, hasPendingUnreads: !!model.unread, focusAnchorId: model.focus ?? null,
		unloadedSpacerHeight: 600, allowHistoryFetch: true, windowId: '0', notifyPinnedToBottom: () => g.lines.push('pinned'), notifyUnpinnedFromBottom: () => g.lines.push('loose'),
		extraListPadding: 48, canAutoAck: false, handleJumpHighlight: (id, ticket) => g.lines.push(`highlight ${id ?? '-'} ${ticket}`),
	});
	manager = m;
	return (
		<div style={{width: 300, height: model.height ?? 400}}>
			<Scroller ref={m.ref} className="mine" onScroll={m.scrollHandle} onScrollIntent={m.scrollHandleUserIntent} onResize={m.scrollHandleResize}>
				{model.before && <div style={{height: 600, flexShrink: 0}} />}
				{model.messages.flatMap((x: any) => [
					model.unread === x.id && <div key="new" id="new-messages-bar" style={{height: 20, flexShrink: 0}} />,
					<div key={x.id} id={`chat-messages-${model.channel}-${x.id}`} data-channel-id={model.channel} data-message-id={x.id} style={{height: x.h, flexShrink: 0}}>{x.id}</div>,
				])}
				{model.after && <div style={{height: 600, flexShrink: 0}} />}
			</Scroller>
		</div>
	);
}
