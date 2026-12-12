// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Invitations to groups of the Friends service. Such a group is joined only by
// accepting, and Fluxer has no screen for that. The friends/DMs area answers
// `people.groupInvitations` and `people.answerGroupInvitation` and pushes the
// list on topic `people` after every READY and whenever it changes. On accept
// the group arrives in the DM list by itself with the next snapshot.

import {makeAutoObservable, runInAction} from 'mobx';
import {RelayError, RelayHost} from '../host/RelayHost';

/** Fluxer's partial user, as the friends/DMs area sends it. */
export interface InvitationUser {
	id: string;
	username: string;
	global_name?: string | null;
	avatar?: string | null;
}

export interface GroupInvitation {
	/** The group's Fluxer channel id. */
	channel_id: string;
	name: string;
	inviter: InvitationUser;
}

class RelayGroupInvitations {
	list: Array<GroupInvitation> = [];
	/** Channel ids with an answer on its way. */
	answering = new Set<string>();
	error: RelayError | null = null;
	private started = false;

	constructor() {
		makeAutoObservable(this);
	}

	/** Called by the DM list row; safe to call on every mount. */
	start(): void {
		if (this.started || !RelayHost.connected) return;
		this.started = true;
		RelayHost.subscribe('people', (value) => {
			const list = (value as {group_invitations?: Array<GroupInvitation>} | null)?.group_invitations;
			if (Array.isArray(list)) runInAction(() => (this.list = list));
		});
		RelayHost.call<Array<GroupInvitation>>('people.groupInvitations')
			.then((list) => runInAction(() => (this.list = Array.isArray(list) ? list : [])))
			.catch(() => {
				// Not signed in to the Friends service: no invitations to show.
			});
	}

	async answer(channelId: string, accept: boolean): Promise<boolean> {
		this.error = null;
		this.answering.add(channelId);
		try {
			await RelayHost.call('people.answerGroupInvitation', {channel_id: channelId, accept});
			runInAction(() => (this.list = this.list.filter((invitation) => invitation.channel_id !== channelId)));
			return true;
		} catch (error) {
			runInAction(() => (this.error = error as RelayError));
			return false;
		} finally {
			runInAction(() => this.answering.delete(channelId));
		}
	}
}

export default new RelayGroupInvitations();

export function inviterName(user: InvitationUser): string {
	return user.global_name || user.username;
}
