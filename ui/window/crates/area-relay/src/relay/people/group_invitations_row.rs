// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/people/GroupInvitationsRow.tsx

use crate::relay::screens::open_group_invitations;
use crate::relay::state::relay_group_invitations::relay_group_invitations;
use shared::mention_badge::MentionBadge;
use css::DirectMessageList as styles;
use icons::{EnvelopeSimpleIcon, Weight};
use state::slots::RelayRow;
use ui::Trans;
use view::prelude::*;

/// "Group invitations" at the top of the direct messages, only while there are some.
#[component]
pub fn RelayGroupInvitationsRow(item: Callback<(Callback<()>, Node), Node>) -> Node {
    use_effect((), || relay_group_invitations().start());
    let count = relay_group_invitations().count();
    if count == 0 {
        return Node::Empty;
    }
    let inner = jsx! {
        <div className={styles::clickableItemInner} data-flx="relay.group-invitations.row">
            <div className={styles::clickableItemContent}>
                <div className={styles::clickableItemIcon}><EnvelopeSimpleIcon weight={Weight::Fill} className={styles::iconSize5} /></div>
                <span className={styles::clickableItemText}><Trans>"Group invitations"</Trans></span>
            </div>
            <MentionBadge mentionCount={u32::try_from(count).unwrap_or(u32::MAX)} />
        </div>
    };
    item.call((Callback::new(|()| open_group_invitations()), inner))
}

pub fn row(row: RelayRow) -> Node {
    jsx! { <RelayGroupInvitationsRow item={row.item} /> }
}
