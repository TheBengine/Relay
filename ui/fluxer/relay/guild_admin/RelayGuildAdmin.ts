// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Server administration (guild_admin area): what Fluxer's screens may offer
// in a Relay community. Fluxer's own checks decide most of it through the
// permission bits the bridge sends; this file covers the rest. Rust side and
// the full list: docs/fluxer-ui/server-admin-mapping.md sections 3 and 9.

import Guilds from '@app/features/guild/state/Guilds';
import {http} from '@app/features/platform/transport/RestTransport';
import * as ToastCommands from '@app/features/ui/commands/ToastCommands';
import {Permissions} from '@fluxer/constants/src/ChannelConstants';
import {ThreadPermissionFlags} from '@fluxer/constants/src/ThreadPermissionUtils';
import {phoneHidesTab} from '../host/RelayPhone';
import {phoneWords} from '../host/RelayPhoneWords';

/** Guild features the bridge sets (`guild_admin::caps`). */
export const RELAY_FEATURE_ENCRYPTED = 'RELAY_ENCRYPTED';
export const RELAY_FEATURE_OPEN = 'RELAY_OPEN';
export const RELAY_FEATURE_WEBHOOKS = 'RELAY_WEBHOOKS';
export const RELAY_FEATURE_LINK_PREVIEWS = 'RELAY_LINK_PREVIEWS';

/**
 * Everything a Relay administrator can do in a community without webhooks or
 * link previews. Must equal `perms::expand(PERMISSION_ALL)` in Rust without
 * those two (a Rust test reads this list).
 */
// relay-permissions-begin
const RELAY_ALL = [
	Permissions.VIEW_CHANNEL,
	Permissions.READ_MESSAGE_HISTORY,
	Permissions.VIEW_CHANNEL_MEMBERS,
	Permissions.SEND_MESSAGES,
	Permissions.ADD_REACTIONS,
	Permissions.ATTACH_FILES,
	Permissions.SEND_POLLS,
	ThreadPermissionFlags.CREATE_PUBLIC_THREADS,
	ThreadPermissionFlags.SEND_MESSAGES_IN_THREADS,
	ThreadPermissionFlags.MANAGE_THREADS,
	Permissions.CONNECT,
	Permissions.SPEAK,
	Permissions.USE_VAD,
	Permissions.REQUEST_TO_SPEAK,
	Permissions.STREAM,
	Permissions.MANAGE_CHANNELS,
	Permissions.MANAGE_EXPRESSIONS,
	Permissions.CREATE_EXPRESSIONS,
	Permissions.MANAGE_MESSAGES,
	Permissions.PIN_MESSAGES,
	Permissions.BYPASS_SLOWMODE,
	Permissions.KICK_MEMBERS,
	Permissions.BAN_MEMBERS,
	Permissions.MODERATE_MEMBERS,
	Permissions.VIEW_AUDIT_LOG,
	Permissions.CREATE_INSTANT_INVITE,
	Permissions.MANAGE_ROLES,
	Permissions.ADMINISTRATOR,
	Permissions.MANAGE_GUILD,
];
// relay-permissions-end

/** The one bit per Relay permission that the role editor offers. */
const RELAY_ROLE_EDITOR = new Set<bigint>([
	Permissions.VIEW_CHANNEL,
	Permissions.SEND_MESSAGES,
	Permissions.CONNECT,
	Permissions.STREAM,
	Permissions.MANAGE_CHANNELS,
	Permissions.MANAGE_MESSAGES,
	Permissions.KICK_MEMBERS,
	Permissions.BAN_MEMBERS,
	Permissions.MODERATE_MEMBERS,
	Permissions.CREATE_INSTANT_INVITE,
	Permissions.MANAGE_ROLES,
	Permissions.ADMINISTRATOR,
]);

/** A channel rule in Relay can only allow or deny these four. */
const RELAY_CHANNEL_EDITOR = new Set<bigint>([
	Permissions.VIEW_CHANNEL,
	Permissions.SEND_MESSAGES,
	Permissions.CONNECT,
	Permissions.STREAM,
]);

/** Positions of Relay's built-in Moderator and Administrator roles (`view::BUILTIN_*`). */
const RELAY_BUILTIN_ROLE_POSITIONS = new Set([1001, 1002]);

function features(guildId: string): ReadonlySet<string> | null {
	return Guilds.getGuild(guildId)?.features ?? null;
}

/** True for a community the bridge made from a Relay server. */
export function isRelayGuild(guildId: string): boolean {
	const set = features(guildId);
	return set != null && (set.has(RELAY_FEATURE_ENCRYPTED) || set.has(RELAY_FEATURE_OPEN));
}

/**
 * What ADMINISTRATOR stands for in a Relay community. Fluxer turns it into
 * every permission, which would offer screens Relay cannot back.
 */
export function relayAdministratorPermissions(guildId: string, fluxerAll: bigint): bigint {
	const set = features(guildId);
	if (set == null || !isRelayGuild(guildId)) return fluxerAll;
	let bits = RELAY_ALL.reduce((all, bit) => all | bit, 0n);
	if (set.has(RELAY_FEATURE_WEBHOOKS)) bits |= Permissions.MANAGE_WEBHOOKS;
	if (set.has(RELAY_FEATURE_LINK_PREVIEWS)) bits |= Permissions.EMBED_LINKS;
	return bits;
}

interface SpecLike<T> {
	permissions: Array<T & {flag: bigint}>;
}

function onlyFlags<S extends SpecLike<object>>(specs: Array<S>, keep: ReadonlySet<bigint>): Array<S> {
	return specs
		.map((spec) => ({...spec, permissions: spec.permissions.filter((entry) => keep.has(entry.flag))}))
		.filter((spec) => spec.permissions.length > 0);
}

/** The role editor's permission list, cut to what a Relay role can hold. */
export function relayRolePermissionSpecs<S extends SpecLike<object>>(specs: Array<S>): Array<S> {
	return onlyFlags(specs, RELAY_ROLE_EDITOR);
}

/** The channel permission editor's list, cut to what a Relay channel rule can hold. */
export function relayChannelPermissionSpecs<S extends SpecLike<object>>(specs: Array<S>): Array<S> {
	return onlyFlags(specs, RELAY_CHANNEL_EDITOR);
}

/** Relay's built-in Moderator and Administrator roles cannot be edited or removed. */
export function relayIsBuiltinRole(role: {position: number; isEveryone?: boolean}): boolean {
	return !role.isEveryone && RELAY_BUILTIN_ROLE_POSITIONS.has(role.position);
}

/** Community settings tabs with nothing Relay can back. */
const RELAY_HIDDEN_GUILD_TABS = new Set<string>([
	// Verification level, explicit content filter, 18+, content warning, 2FA
	// for moderators, member DMs: none exists in Relay.
	'moderation',
]);

export function relayHidesGuildTab(tabType: string): boolean {
	return RELAY_HIDDEN_GUILD_TABS.has(tabType) || phoneHidesTab(tabType);
}

/**
 * Parts of Fluxer's screens with no Relay counterpart. Every place that
 * checks one of these is a `relay-patch` line in ui/fluxer-patches/guild_admin
 * or ui/fluxer-patches/window.
 */
export type RelayMissing =
	| 'afk_channel'
	| 'guild_visits'
	| 'default_notifications'
	| 'text_channel_names'
	| 'owner_crown'
	| 'role_icon'
	| 'role_display_options'
	| 'pause_invites'
	| 'delete_my_messages'
	| 'report_community'
	| 'join_messages'
	| 'message_history_threshold'
	| 'ban_options'
	| 'link_and_media_channels'
	| 'voice_channel_settings'
	| 'channel_safety'
	| 'channel_kind_change'
	| 'thread_defaults'
	| 'thread_options'
	| 'private_threads'
	| 'member_dates'
	| 'community_privacy'
	| 'community_profile'
	| 'mobile_push'
	| 'publish'
	| 'hide_previews'
	| 'delete_attachment'
	| 'remove_others_reactions'
	| 'page_links'
	| 'theme_links'
	| 'translation_help'
	| 'fluxer_two_factor'
	| 'connected_apps'
	| 'copy_ids'
	| 'call_windows'
	| 'username_change'
	| 'profile_local_time';

export function relayOffers(_feature: RelayMissing): boolean {
	// The new window only shows Relay communities.
	return false;
}

interface RelayHostLike {
	call(method: string, params?: Record<string, unknown>): Promise<unknown>;
}

const RELAY_INVITATION = 'https://thebengine.github.io/Relay/#';

/** What a click on a Relay invitation in a message does: open the join screen. */
export function relayInvitationAction(url: string): (() => void) | null {
	const host = (globalThis as unknown as {__relayHost?: RelayHostLike}).__relayHost;
	if (!url.startsWith(RELAY_INVITATION) || !host) return null;
	return () => {
		host.call('guild_admin.openInvitation', {link: url}).catch(() => {
			ToastCommands.createToast({type: 'error', children: 'This invitation link is not complete.'});
		});
	};
}

/**
 * Copy an invitation made here. The page only knows its `rlh_` handle; Rust
 * writes the real link to the clipboard, so the link never enters the page.
 * Goes through the Relay-only channel (`window.__relayHost`, from
 * ui/fluxer/relay/host/RelayHost.ts) to `guild_admin.copyInvite`.
 */
export async function relayCopyInvite(handle: string | null | undefined): Promise<boolean> {
	const host = (globalThis as unknown as {__relayHost?: RelayHostLike}).__relayHost;
	if (!handle || !host) return false;
	try {
		await host.call('guild_admin.copyInvite', {handle});
		return true;
	} catch (error) {
		console.error('[relay] could not copy the invitation', error);
		return false;
	}
}

/**
 * What one invitation allows, after "Copy the invitation below…". An invitation
 * to an end-to-end encrypted community works once for 24 hours and carries a
 * one-time secret that lets the friend's Relay check that the link came from
 * this device. An open community's invitation has the limits chosen in the
 * window (`relayInviteLimitsChoosable`).
 */
export function relayInviteTerms(guildId: string, uses = 1, seconds = 86400): string {
	const set = features(guildId);
	if (set?.has(RELAY_FEATURE_ENCRYPTED)) {
		return 'It works once, for one person, for 24 hours, and lets their Relay check that the invitation came from you.';
	}
	const who = uses === 1 ? 'once, for one person' : `for ${uses} people`;
	return `It works ${who}, for ${relayDuration(seconds)}.`;
}

/** Only an open community's invitations can work more than once or longer. */
export function relayInviteLimitsChoosable(guildId: string): boolean {
	return features(guildId)?.has(RELAY_FEATURE_OPEN) === true;
}

function relayDuration(seconds: number): string {
	const plural = (n: number, unit: string) => `${n} ${unit}${n === 1 ? '' : 's'}`;
	if (seconds % 86400 === 0) return plural(seconds / 86400, 'day').replace(/^1 day$/, '24 hours');
	if (seconds % 3600 === 0) return plural(seconds / 3600, 'hour');
	return plural(Math.max(1, Math.round(seconds / 60)), 'minute');
}

/**
 * Leaving a Relay community only removes it from this PC (Relay has no
 * self-leave on the server; the bridge sends `ForgetCommunity`). Same words as
 * the Network tab's "Remove from this PC".
 */
export const RELAY_LEAVE = {
	menu: phoneWords('Remove from this PC'),
	title: (name: string) => phoneWords(name ? `Remove ${name} from this PC?` : 'Remove this community from this PC?'),
	body:
		'This signs you out here and removes the saved connection. You stay a member: the people who run the community still see you in its member list. Your account, messages and encryption keys are kept, and you can add the community again later with an invitation.',
	toast: phoneWords('Removed from this PC'),
	failedTitle: 'Could not remove the community',
	failedBody:
		'If this is the only community you are signed in to here, use Log out in your account menu instead. Otherwise try again in a moment.',
};

/**
 * Webhooks (open communities only). Relay shows a webhook's secret address
 * once, when it is made or given a new secret. Rust keeps it in memory and
 * copies it (`guild_admin.copyWebhook`); the page never holds it. Relay
 * webhooks have no picture of their own.
 */
export const RELAY_WEBHOOK = {
	addressLabel: 'Webhook address',
	addressNote: phoneWords(
		'The address contains a secret, so Relay only keeps it on this PC until you close Relay. Copy it into the service that should post here. If it is lost, make a new secret: you get a new address and the old one stops working.',
	),
	copy: 'Copy address',
	renew: 'New secret',
	renewConfirm: 'Make new secret',
	renewWarning: 'Anything that uses the old address stops posting here until you give it the new one.',
	copied: 'Webhook address copied',
	renewed: 'New address copied. The old one no longer works.',
	renewFailed: 'Relay could not make a new secret. Try again in a moment.',
};

export async function relayCopyWebhook(webhookId: string): Promise<boolean> {
	const host = (globalThis as unknown as {__relayHost?: RelayHostLike}).__relayHost;
	if (!host) return false;
	try {
		await host.call('guild_admin.copyWebhook', {webhook_id: webhookId});
		ToastCommands.success(RELAY_WEBHOOK.copied);
		return true;
	} catch (error) {
		const message = (error as {message?: string})?.message;
		ToastCommands.error(message || 'Relay could not copy the address.');
		return false;
	}
}

export async function relayRenewWebhook(webhookId: string): Promise<boolean> {
	try {
		await http.post(`/webhooks/${webhookId}/relay-secret`);
	} catch (error) {
		console.error('[relay] could not replace the webhook secret', error);
		ToastCommands.error(RELAY_WEBHOOK.renewFailed);
		return false;
	}
	const host = (globalThis as unknown as {__relayHost?: RelayHostLike}).__relayHost;
	try {
		await host?.call('guild_admin.copyWebhook', {webhook_id: webhookId});
		ToastCommands.success(RELAY_WEBHOOK.renewed);
	} catch {
		ToastCommands.success('New secret made. Use Copy address to copy it.');
	}
	return true;
}

/**
 * Channel permissions. A Relay channel rule for a role or member is a full
 * list of what is allowed in that channel; everything else is denied, so the
 * permission buttons have two states (allow, deny) and no "inherit". Every
 * community in Relay's window is a Relay community.
 */
export function relayTwoStateRules(): boolean {
	return true;
}

export const RELAY_CHANNEL_RULE_NOTE =
	"In Relay, this channel's rule replaces the usual permissions here: anything not allowed is denied.";
