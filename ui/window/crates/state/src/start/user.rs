// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::app::resettable_states::register;

/// What these stores begin when the page starts: persistence, reactions, listeners.
pub fn start() {
    register("Users", || crate::users().reset_account_state());
    // `AccountScopedWork` of the source, which ends at the same moment.
    register("MemberPresenceSubscription", || crate::member_presence_subscription().clear_all());
    register("OwnProfileBadges", || crate::own_profile_badges().clear());
    register("UserProfile", || crate::user_profile().handle_gateway_ready());
    register("AuthSession", || crate::auth_sessions().reset());
    crate::notification::notification::start();
    crate::presence::presence::start();
}
