// SPDX-License-Identifier: AGPL-3.0-or-later
// What the server says of itself, for every scene that does not answer it in its own way.
import RuntimeConfig from '@app/features/app/state/RuntimeConfig';
import {answers} from './scene';

const at = location.origin;
const runtime = {
	staticCdnEndpoint: `${at}/static`, mediaEndpoint: `${at}/media`, webAppEndpoint: at, apiEndpoint: `${at}/api`, apiPublicEndpoint: `${at}/api`,
	inviteEndpoint: `${at}/invite`, giftEndpoint: `${at}/gift`, marketingEndpoint: at, features: {}, community: {}, services: {}, registration: {}, sso: null, limits: null, guildBadges: [],
	appPublic: {branding: {product_name: 'Relay'}, legal: {}},
};
/** `put` only when all is imported: some stores ask the server as soon as they are made and there is one. */
export const running = answers([[RuntimeConfig, 'getSnapshotOrNull', () => runtime], [RuntimeConfig, 'readableSnapshot', () => runtime]]);
