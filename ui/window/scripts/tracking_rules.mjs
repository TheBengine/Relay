// SPDX-License-Identifier: AGPL-3.0-or-later
// Writes crates/state/src/messaging/tracking_url_rules.json from Fluxer's TrackingUrlRules.ts.
// node --experimental-strip-types scripts/tracking_rules.mjs <fluxer_app/src>
import {writeFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';

const {TRACKING_URL_RULES} = await import(pathToFileURL(`${process.argv[2]}/features/messaging/utils/TrackingUrlRules.ts`));
const written = (key, value) => (value instanceof RegExp ? {source: value.source, flags: value.flags} : value);
const lines = TRACKING_URL_RULES.map((rule) => JSON.stringify(rule, written));
writeFileSync(new URL('../crates/state/src/messaging/tracking_url_rules.json', import.meta.url), `[\n${lines.join(',\n')}\n]\n`);
