// SPDX-License-Identifier: AGPL-3.0-or-later
export default {
	'page/gate-windows': [
		'click #consent', 'wait 300', 'click [data-flx="channel.channel-access-gate-modal.button.cancel"]', 'wait 300',
		'click #consent', 'wait 300', 'click [data-flx="channel.channel-access-gate-modal.button.primary"]', 'wait 300',
		'click #closed', 'wait 300', 'press Escape', 'wait 300',
	],
	'page/header': ['click #width', 'click #width', 'press Tab', 'press Tab'],
	'page/header-members': ['press Tab', 'press Tab', 'wait 600'],
};
