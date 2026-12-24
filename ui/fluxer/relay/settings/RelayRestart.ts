// SPDX-License-Identifier: AGPL-3.0-or-later
import {RelayHost} from '../host/RelayHost';
import type {PanelView} from '../state/FlowTypes';
import styles from './RelayRestart.module.css';

// Runs once for the lifetime of the desktop page, including sign-in and server switches.
export function watchRestart(): void {
	const scope = {panel: 'updates', guild_id: null};
	const button = document.createElement('button');
	button.type = 'button';
	button.className = styles.restart;
	let revision = 0;
	let pending = false;
	let current: PanelView | undefined;

	function render(view: PanelView) {
		current = view;
		const section = view.sections.find((s) => s.id === 'relay-updates');
		const restart = section?.actions.find((a) => a.id.startsWith('restart_'));
		if (!section || !restart) {
			button.remove();
			button.onclick = null;
			return;
		}
		button.textContent = restart.label;
		button.disabled = pending || !restart.enabled;
		const details = section.blocks.flatMap((b) =>
			b.kind === 'error' || b.kind === 'note' || b.kind === 'text' ? [b.text] : [],
		);
		button.title = details.join('\n');
		button.onclick = async () => {
			if (pending || !restart.enabled) return;
			if (restart.confirm && !window.confirm(restart.confirm.body)) return;
			pending = true;
			button.disabled = true;
			try {
				await RelayHost.call('panel.action', {...scope, action: restart.id});
			} catch (error) {
				if (error instanceof Error) window.alert(error.message);
			} finally {
				pending = false;
				if (current) render(current);
			}
		};
		if (!button.isConnected) document.body.append(button);
	}

	RelayHost.subscribe('panel', (value) => {
		const event = value as {panel: string; view: PanelView};
		if (event.panel !== scope.panel) return;
		revision++;
		render(event.view);
	});
	// Never overwrite a newer push with a late startup snapshot.
	RelayHost.call<PanelView>('panel.get', scope)
		.then((view) => {
			if (!revision) render(view);
		})
		.catch(() => undefined);
}
