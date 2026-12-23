// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageTimeoutIndicator.tsx

use base::{tr, Id, Permissions};
use css::Message as styles;
use icons::ClockIcon;
use state::user::date_formatting::get_formatted_date_time;
use state::permissions::permission::On;
use state::{guild_members, permission};
use ui::{Tooltip, TooltipMaxWidth};
use ui_base::theme::rem_from_px;
use view::prelude::*;

/// A clock before the name of somebody who may not write for a while, for those who may end that.
#[component]
pub fn MessageTimeoutIndicator(guild_id: Option<Id>, user_id: Id) -> Node {
    let Some(guild) = guild_id.filter(|guild| permission().can(Permissions::MODERATE_MEMBERS, On::Guild(*guild))) else {
        return Node::Empty;
    };
    let Some(until) = guild_members().get_communication_disabled_until(Some(guild), Some(user_id)) else { return Node::Empty };
    let timeout_date = get_formatted_date_time(until);
    jsx! {
        <Tooltip text={tr!("Timeout until {timeoutDate}", timeoutDate = timeout_date)} maxWidth={TooltipMaxWidth::None}>
            <span className={styles::messageTimeoutIndicator} role="img" aria-label={tr!("Timed out")}
                data-flx="channel.message-timeout-indicator.message-timeout-indicator">
                <ClockIcon size={rem_from_px(16)} weight="bold" data-flx="channel.message-timeout-indicator.clock-icon" />
            </span>
        </Tooltip>
    }
}
