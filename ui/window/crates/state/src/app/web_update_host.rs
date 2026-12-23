// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/WebUpdateHost.ts

use super::network_origin::{Address, OFFICIAL_WEB_APP_HOSTS};

pub fn is_web_update_host(host: &str, web_app_endpoint: &str) -> bool {
    OFFICIAL_WEB_APP_HOSTS.contains(&host) || Address::parse(web_app_endpoint).is_some_and(|url| url.host() == host)
}
