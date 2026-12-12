// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Server-settings tabs owned by the server admin thread (for example the
// moderators' report queue). RelaySettingsTabs.tsx adds them after Relay's
// own tabs, so that thread can add tabs here without touching other files.

import {Permissions} from '@fluxer/constants/src/ChannelConstants';
import {FlagIcon} from '@phosphor-icons/react';
import type React from 'react';
import type {RelayGuildTab} from '../settings/RelaySettingsTabs';
import RelayReportsTab from './RelayReportsTab';

export type RelayAdminGuildTabType = 'relay_reports';

export const RELAY_ADMIN_GUILD_TABS: Array<RelayGuildTab> = [
	{
		type: 'relay_reports',
		category: 'guild_settings',
		label: 'Reports',
		icon: FlagIcon,
		adminOnly: false,
		// Relay's "manage members" permission (kick, ban, timeouts) reads reports.
		permission: Permissions.KICK_MEMBERS,
		component: RelayReportsTab as React.ComponentType<Record<string, unknown>>,
	},
];
