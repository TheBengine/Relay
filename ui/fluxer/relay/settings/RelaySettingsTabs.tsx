// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Every Relay-only settings tab and where it goes in Fluxer's settings. The
// relay-patch lines in Fluxer's registries (listed in ui/fluxer/relay/PATCHES.md)
// only spread these lists in, so adding a Relay tab never touches Fluxer's
// files again. Inventory rows in brackets.

import {
	ArrowsClockwiseIcon,
	CloudArrowUpIcon,
	DatabaseIcon,
	DiscordLogoIcon,
	FileArrowUpIcon,
	HardDrivesIcon,
	type Icon,
	LifebuoyIcon,
	LinkSimpleIcon,
	LockKeyIcon,
	ShareNetworkIcon,
	SparkleIcon,
	UsersThreeIcon,
} from '@phosphor-icons/react';
import type {I18n, MessageDescriptor} from '@lingui/core';
import {msg} from '@lingui/core/macro';
import type React from 'react';
import {createElement} from 'react';
import {RELAY_ADMIN_GUILD_TABS, type RelayAdminGuildTabType} from '../guild_admin/RelayAdminTabs';
import type {RelayPanel as PanelId} from '../host/methods';
import {phoneHidesTab} from '../host/RelayPhone';
import RelayConnectionsTab from './RelayConnectionsTab';
import RelayEncryptionTab from './RelayEncryptionTab';
import {RelayPanel} from './RelayPanel';
import RelayVoiceVideoTab from './RelayVoiceVideoTab';

type TabComponent = React.ComponentType<Record<string, unknown>>;

function panelTab(panel: PanelId, tabId: string): TabComponent {
	const Tab = (props: Record<string, unknown>) =>
		createElement(RelayPanel, {panel, tabId, guildId: typeof props.guildId === 'string' ? props.guildId : undefined});
	Tab.displayName = `RelayPanel(${panel})`;
	return Tab;
}

/** A tab's name: Relay's own tabs use lingui descriptors so they follow the page language. */
export type RelayTabLabel = string | MessageDescriptor;

export function relayTabLabel(i18n: I18n, label: RelayTabLabel): string {
	return typeof label === 'string' ? label : i18n._(label);
}

export interface RelayUserTab {
	type: string;
	category: 'user_settings' | 'app_settings';
	label: MessageDescriptor;
	icon: Icon;
	/** Fluxer tab this one is placed after in the list. */
	after: string;
	component: TabComponent;
}

/** New user-settings tabs. */
const ALL_USER_TABS: Array<RelayUserTab> = [
	{type: 'relay_encryption', category: 'user_settings', label: msg`Encryption`, icon: LockKeyIcon, after: 'privacy_safety', component: RelayEncryptionTab as TabComponent}, // R1-R9
	{type: 'relay_connections', category: 'app_settings', label: msg`Network`, icon: ShareNetworkIcon, after: 'voice_video', component: RelayConnectionsTab as TabComponent}, // R37-R40
	{type: 'relay_storage', category: 'app_settings', label: msg`Storage`, icon: DatabaseIcon, after: 'advanced_settings', component: panelTab('storage', 'relay_storage')}, // R52
	{type: 'relay_updates', category: 'app_settings', label: msg`Updates`, icon: ArrowsClockwiseIcon, after: 'relay_storage', component: panelTab('updates', 'relay_updates')}, // R61
	{type: 'relay_help', category: 'app_settings', label: msg`Help`, icon: LifebuoyIcon, after: 'relay_updates', component: panelTab('help', 'relay_help')}, // R62
];
export const RELAY_USER_TABS = ALL_USER_TABS.filter((tab) => !phoneHidesTab(tab.type));

/** Fluxer tabs whose content Relay replaces (same place in the list, same id). */
/**
 * Fluxer user-settings tabs hidden in Relay's window (relay-patch 011), in
 * the sidebar and in settings search. "Connections" links accounts on
 * Fluxer's cloud; Relay's own connections are the Network tab. "Applications"
 * makes bots for Fluxer's API, which Relay does not have.
 */
export const RELAY_HIDDEN_USER_TABS: ReadonlyArray<string> = [
	'linked_accounts',
	'authorized_apps',
	'applications',
	...(phoneHidesTab('keybinds') ? ['keybinds'] : []),
];

export const RELAY_REPLACED_USER_TABS: Record<string, TabComponent> = {
	voice_video: RelayVoiceVideoTab as TabComponent, // R13-R35
};

/** Relay panels shown as an extra section at the end of a Fluxer tab. */
export const RELAY_USER_TAB_ADDITIONS: Record<string, TabComponent> = {
	account_security: panelTab('account', 'account_security'), // R54-R58
	privacy_safety: panelTab('this_pc', 'privacy_safety'), // R59 R60
	advanced_settings: panelTab('desktop', 'advanced_settings'), // R63-R66
};

export type RelayGuildTabType =
	| 'relay_hosting'
	| 'relay_hosts'
	| 'relay_backups'
	| 'relay_uploads'
	| 'relay_chat_features'
	| 'relay_discord'
	| RelayAdminGuildTabType;

export interface RelayGuildTab {
	type: RelayGuildTabType;
	category: 'guild_settings' | 'integrations';
	label: RelayTabLabel;
	icon: Icon;
	/** Only the community's owner/administrators see it (the panel says why if not). */
	adminOnly: boolean;
	/** The Fluxer permission that shows the tab (for example moderators' tabs); wins over adminOnly. */
	permission?: bigint;
	component: TabComponent;
}

/** New server-settings tabs (the admin thread agreed they go in GuildSettingsConstants first). */
const ALL_GUILD_TABS: Array<RelayGuildTab> = [
	{type: 'relay_hosting', category: 'guild_settings', label: msg`Hosting`, icon: HardDrivesIcon, adminOnly: true, component: panelTab('hosting', 'relay_hosting')}, // R42 R46
	{type: 'relay_hosts', category: 'guild_settings', label: msg`Hosts`, icon: UsersThreeIcon, adminOnly: false, component: panelTab('hosts', 'relay_hosts')}, // R43-R45
	{type: 'relay_backups', category: 'guild_settings', label: msg`Backups`, icon: CloudArrowUpIcon, adminOnly: true, component: panelTab('backups', 'relay_backups')}, // R47
	{type: 'relay_uploads', category: 'guild_settings', label: msg`File limits`, icon: FileArrowUpIcon, adminOnly: true, component: panelTab('uploads', 'relay_uploads')}, // R49
	{type: 'relay_chat_features', category: 'integrations', label: msg`Chat features`, icon: SparkleIcon, adminOnly: true, component: panelTab('chat_features', 'relay_chat_features')}, // R50
	{type: 'relay_discord', category: 'integrations', label: msg`Discord sharing`, icon: DiscordLogoIcon, adminOnly: true, component: panelTab('discord', 'relay_discord')}, // R48
	// The server admin thread's tabs (reports ...), filled in guild_admin/RelayAdminTabs.ts.
	...RELAY_ADMIN_GUILD_TABS,
];
export const RELAY_GUILD_TABS = ALL_GUILD_TABS.filter((tab) => !phoneHidesTab(tab.type));

/** Entry points outside settings, for the patch list. */
export const RELAY_ENTRY_POINTS = {
	/** "Add a Server" → "Join a community": RelayScreens.openFlow('join') (R39), relay:// links too (R40). */
	join: LinkSimpleIcon,
};
