// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/invite/hooks/useInviteRevoke.ts

use base::{texts, tr, wire};
use state::invite::invite_commands;
use state::slots::{InviteListPart, INVITE_LIST_PART};
use std::rc::Rc;
use ui::dialogs::alerts::show_generic_error_modal;
use view::prelude::*;

pub fn invites_load_failed() {
    show_generic_error_modal(Some(tr!("Couldn't load invites")), texts::TRY_AGAIN_IN_A_MOMENT);
}

fn revoke(code: Str) {
    view::spawn(async move {
        if invite_commands::remove(&code).await.is_err() {
            show_generic_error_modal(Some(tr!("Couldn't revoke invite")), tr!("The link may still work. Try again in a moment."));
        }
    });
}

pub struct InviteParts {
    pub toggle: Node,
    pub header: Node,
    pub items: Vec<Node>,
}

/// The parts of a list of invites; the page puts its own boxes around them.
pub fn invite_parts(invites: &[Rc<wire::Invite>], show_channel: bool, show_created: State<bool>) -> InviteParts {
    let created = show_created.get();
    let items = invites.iter().map(|invite| {
        let item = INVITE_LIST_PART.call(InviteListPart::Item {
            invite: invite.clone(),
            show_channel,
            show_created: created,
            on_revoke: Callback::new(revoke),
        });
        Node::keyed_fragment(Some(invite.code.clone()), vec![item])
    });
    InviteParts {
        items: items.collect(),
        toggle: INVITE_LIST_PART
            .call(InviteListPart::DateToggle { show_created: created, on_toggle: Callback::new(move |on| show_created.set(on)) }),
        header: INVITE_LIST_PART.call(InviteListPart::Header { show_channel, show_created: created }),
    }
}
