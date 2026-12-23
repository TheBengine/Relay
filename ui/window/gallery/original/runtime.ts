// SPDX-License-Identifier: AGPL-3.0-or-later
// A server to know of before the scenes are read: some of them make communities and people at once.
import RuntimeConfig from '@app/features/app/state/RuntimeConfig';

const at = location.origin;
const runtime = {
	staticCdnEndpoint: `${at}/static/`, mediaEndpoint: `${at}/media`, webAppEndpoint: at, apiEndpoint: `${at}/api`, apiPublicEndpoint: `${at}/api`,
	inviteEndpoint: `${at}/invite`, giftEndpoint: `${at}/gift`, marketingEndpoint: at, features: {}, community: {}, services: {}, appPublic: {branding: {product_name: 'Fluxer'}}, registration: {}, sso: null, limits: null, guildBadges: [],
};
for (const name of ['getSnapshotOrNull', 'readableSnapshot']) Object.defineProperty(RuntimeConfig, name, {configurable: true, writable: true, value: () => runtime});
Object.defineProperty(RuntimeConfig, 'transportApiEndpoint', {configurable: true, writable: true, value: `${at}/api`});
