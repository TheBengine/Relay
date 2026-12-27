// SPDX-License-Identifier: AGPL-3.0-or-later
import {RelayHost} from '../host/RelayHost';
import {onPhone} from '../host/RelayPhone';
import type {PanelView} from '../state/FlowTypes';
import styles from './RelayRestart.module.css';

// A phone downloads only when the person says so, and Android installs. The step is
// shown here until it is done or put off; Settings has it after that.
function onThePhone(section: PanelView['sections'][number]) {
	if (!onPhone || !section.actions.some((a) => a.id === 'later')) return undefined;
	return section.actions.find((a) => a.id === 'download' || a.id === 'install');
}

// Runs once for the lifetime of the desktop page, including sign-in and server switches.
export function watchRestart(): void {
	const scope = {panel: 'updates', guild_id: null};
	const button = document.createElement('button');
	button.type = 'button';
	button.className = styles.restart;
	const later = document.createElement('button');
	later.type = 'button';
	later.className = `${styles.restart} ${styles.later}`;
	later.textContent = 'Later';
	later.onclick = () => {
		RelayHost.call('panel.action', {...scope, action: 'later'}).catch(() => undefined);
	};
	let revision = 0;
	let pending = false;
	let current: PanelView | undefined;

	function render(view: PanelView) {
		current = view;
		const section = view.sections.find((s) => s.id === 'relay-updates');
		const restart = section?.actions.find((a) => a.id.startsWith('restart_')) ?? (section && onThePhone(section));
		if (!section || !restart) {
			button.remove();
			later.remove();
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
		if (!onPhone) return;
		button.classList.add(styles.beside);
		if (!later.isConnected) document.body.append(later);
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
