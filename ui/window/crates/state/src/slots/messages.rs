// SPDX-License-Identifier: AGPL-3.0-or-later

use super::Confirm;
use crate::guild::guild_mature_content_agree::MatureContentGateReason;
use crate::Channel;
use base::{Id, Str};
use std::rc::Rc;

/// The page that asks for age or consent before a channel, as a dialog.
#[derive(Clone)]
pub struct ChannelAccessGate {
    pub channel: Option<Rc<Channel>>,
    pub channel_id: Option<Id>,
    pub guild_id: Option<Id>,
    pub reason: MatureContentGateReason,
    pub on_confirm: Option<Rc<dyn Fn()>>,
    /// A dialog with the same key is shown once.
    pub key: Str,
}

/// `confirm.on_primary` does nothing here; `on_primary` is told whether the box was ticked.
#[derive(Clone)]
pub struct ConfirmWithCheckbox {
    pub confirm: Confirm,
    pub checkbox: Str,
    pub on_primary: Rc<dyn Fn(bool)>,
}

#[derive(Clone)]
pub struct ConfirmHideFavorites {
    /// Where they are switched on again, in bold.
    pub settings_path: Str,
    pub on_primary: Rc<dyn Fn()>,
}

/// The account needs an address, its confirmation or a password first (`openAccountGateFlow`).
#[derive(Clone)]
pub struct AccountGateFlow {
    /// `AccountGateActions`: what the person wanted to do.
    pub action: Str,
    /// `AccountVerificationNeeds`
    pub need: Str,
    /// Does it again, once nothing is missing.
    pub retry: Option<Rc<dyn Fn()>>,
}

crate::slots! {
    pub CHANNEL_ACCESS_GATE(ChannelAccessGate);
    pub CONFIRM_WITH_CHECKBOX(ConfirmWithCheckbox);
    pub CONFIRM_HIDE_FAVORITES(ConfirmHideFavorites);
    pub ACCOUNT_GATE_FLOW(AccountGateFlow);
    /// `InviteAcceptModal`: the invitation with this code, once for each.
    pub INVITE_ACCEPT(Str);
    /// `Popout.isOpen(key)`
    pub POPOUT_IS_OPEN(&'static str) -> bool;
    /// `Popout.close(key)`
    pub CLOSE_POPOUT(&'static str);
}
