// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Server administration (guild_admin area): what Fluxer's screens may offer
// in a Relay community. Fluxer's own checks decide most of it through the
// permission bits the bridge sends; this file covers the rest. Rust side and
// the full list: docs/fluxer-ui/server-admin-mapping.md sections 3 and 9.

import Guilds from '@app/features/guild/state/Guilds';
import {Permissions} from '@fluxer/constants/src/ChannelConstants';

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
	Permissions.USE_EXTERNAL_EMOJIS,
	Permissions.USE_EXTERNAL_STICKERS,
	Permissions.SEND_POLLS,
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
	return RELAY_HIDDEN_GUILD_TABS.has(tabType);
}

/**
 * Parts of Fluxer's screens with no Relay counterpart. Every place that
 * checks one of these is a `relay-patch` line in ui/fluxer-patches/guild_admin.
 */
export type RelayMissing =
	| 'afk_channel'
	| 'guild_visits'
	| 'default_notifications'
	| 'text_channel_names'
	| 'owner_crown'
	| 'owner_transfer'
	| 'role_icon'
	| 'role_display_options'
	| 'pause_invites'
	| 'delete_my_messages'
	| 'report_community'
	| 'join_messages'
	| 'message_history_threshold'
	| 'ban_options'
	| 'invite_to_friends'
	| 'link_and_media_channels'
	| 'voice_channel_settings'
	| 'channel_safety'
	| 'channel_kind_change';

export function relayOffers(_feature: RelayMissing): boolean {
	// The new window only shows Relay communities.
	return false;
}

interface RelayHostLike {
	call(method: string, params?: Record<string, unknown>): Promise<unknown>;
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
