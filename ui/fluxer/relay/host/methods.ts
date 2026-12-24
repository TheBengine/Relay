// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Method and topic names of the Relay-only channel. Generated from
// crates/relay-fluxer-bridge/src/relay_host/methods.rs by
// scripts/update-relay-methods-ts.py; the Rust test
// `typescript_mirror_lists_the_same_methods` fails when the two differ.
// Other streams own call.*, devices.* (voice), clips.*, files.* (messaging) and people.* (friends and DMs).

export const RELAY_METHODS = [
	'audio.catalog',
	'audio.settings.get',
	'audio.settings.patch',
	'audio.settings.save',
	'audio.quick.patch',
	'audio.level',
	'audio.settings.discard',
	'audio.settings.reset',
	'audio.chain.preset',
	'audio.ptt_key.get',
	'audio.ptt_key.set',
	'audio.listen.start',
	'audio.listen.stop',
	'audio.live',
	'audio.setup.get',
	'audio.setup.done',
	'audio.diagnostics.watch',
	'video.settings.get',
	'video.settings.patch',
	'squads.list',
	'squads.create',
	'squads.rename',
	'squads.delete',
	'squads.add',
	'squads.remove',
	'communities.switch',
	'lan.profile.get',
	'lan.profile.set',
	'sounds.get',
	'sounds.patch',
	'sounds.import',
	'sounds.preview',
	'sounds.play',
	'sounds.stop',
	'e2ee.status',
	'e2ee.people',
	'e2ee.verify.get',
	'e2ee.verify.confirm',
	'e2ee.trust.accept',
	'e2ee.verify.remove',
	'e2ee.notice.dismiss',
	'e2ee.devices',
	'e2ee.devices.revoke',
	'e2ee.device.reset',
	'e2ee.open_mode.accept',
	'e2ee.retry',
	'e2ee.backup.status',
	'e2ee.backup.create',
	'e2ee.backup.open',
	'e2ee.backup.messages',
	'e2ee.backup.close',
	'e2ee.transfer.get',
	'e2ee.transfer.start',
	'e2ee.transfer.receive',
	'e2ee.transfer.approve',
	'e2ee.transfer.cancel',
	'protection.get',
	'protection.set',
	'screens.take',
	'flow.open',
	'flow.input',
	'flow.action',
	'flow.close',
	'connection.get',
	'connection.patch',
	'communities.list',
	'communities.problems',
	'communities.sign_out',
	'communities.remove',
	'panel.get',
	'panel.input',
	'panel.action',
	'access.check',
] as const;

export const RELAY_TOPICS = [
	'audio',
	'audio.diagnostics',
	'e2ee',
	'e2ee.backup',
	'e2ee.transfer',
	'connection',
	'flow',
	'panel',
	'screens',
] as const;

type OtherStreamMethod = `call.${string}` | `devices.${string}` | `clips.${string}` | `files.${string}` | `messaging.${string}` | `people.${string}`;

export type RelayMethod = (typeof RELAY_METHODS)[number] | OtherStreamMethod;
export type RelayTopic = (typeof RELAY_TOPICS)[number] | 'call' | 'devices' | 'people' | 'files' | 'messaging.sendWait' | 'messaging.protection';

export const RELAY_PANELS = [
	'hosting',
	'hosts',
	'invites',
	'backups',
	'discord',
	'uploads',
	'chat_features',
	'storage',
	'account',
	'this_pc',
	'updates',
	'help',
	'desktop',
] as const;

export type RelayPanel = (typeof RELAY_PANELS)[number];
