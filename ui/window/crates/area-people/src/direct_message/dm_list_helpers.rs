// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/direct_message/DMListHelpers.ts (the invite rows are of the phone's menu)

use base::Id;
use state::navigation::routes;

/// The conversation an address leads to.
pub fn get_dm_route_channel_id(pathname: &str) -> Option<Id> {
    pathname.strip_prefix(routes::ME)?.strip_prefix('/')?.split('/').next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_conversation() {
        assert_eq!(get_dm_route_channel_id("/channels/@me/123/456"), Some(Id(123)));
        assert_eq!(get_dm_route_channel_id("/channels/@me"), None);
        assert_eq!(get_dm_route_channel_id("/channels/12/34"), None);
    }
}
