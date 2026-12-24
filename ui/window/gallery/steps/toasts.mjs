// SPDX-License-Identifier: AGPL-3.0-or-later
const toast = '[data-flx="ui.toast.toast.toast.click"]';
/** Quicker than one after the other from here. */
const quickly = (...ids) => Object.assign((p) => p.evaluate(async (all) => { for (const id of all) { document.getElementById(id).click(); await 0; } }, ids), {toString: () => `quickly ${ids}`});
export default {
	'toasts/kinds': [
		'click #success', 'click #error', 'click #info', `hover ${toast}`, 'press Tab', 'click #long', 'click #rich', `click ${toast}`, 'click #copy', 'wait 1200', 'wait 800', 'click #copy-quietly',
		'click #success', 'wait 2700', 'wait 500', 'click #error', 'wait 2700', quickly('success', 'error', 'info'), quickly('long', 'success'), 'wait 500',
	],
	'toasts/callbacks': [
		'click #plain', `click ${toast}`, 'click #plain', `focus ${toast}`, 'press a', 'press Enter', 'click #plain', `focus ${toast}`, 'press Space', 'click #click', `click ${toast}`, `focus ${toast}`, 'press Enter', 'press Space',
		'click #destroy-other', 'click #destroy', 'click #timeout', 'wait 1700', 'wait 1700', 'click #short', 'wait 700', 'wait 1200', 'click #default', 'wait 1700', quickly('plain', 'click'), quickly('destroy', 'plain'), quickly('plain', 'destroy'),
	],
	'toasts/anchor': ['click #show', 'click #more', 'click #show', 'click #none', 'click #show', `click ${toast}`],
	'toasts/host': ['click #show', 'click #toggle', 'click #toggle', `click ${toast} >> nth=1`],
};
