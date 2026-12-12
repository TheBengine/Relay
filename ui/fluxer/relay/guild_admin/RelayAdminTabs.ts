// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Server-settings tabs owned by the server admin thread (for example the
// moderators' report queue). RelaySettingsTabs.tsx adds them after Relay's
// own tabs, so that thread can add tabs here without touching other files.

import type {RelayGuildTab} from '../settings/RelaySettingsTabs';

export type RelayAdminGuildTabType = never;

export const RELAY_ADMIN_GUILD_TABS: Array<RelayGuildTab> = [];
