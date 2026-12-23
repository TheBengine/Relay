// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::{Channel, Message};
use base::{Id, Str};
use std::rc::Rc;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MessageSendTooQuick {
    /// Seconds, if known.
    pub retry_after: Option<f64>,
    /// A dialog with the same key is shown once.
    pub key: Option<Str>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MessageSendFailed {
    pub has_attachments: bool,
    /// Relay's own words, in place of "Try sending your message again."
    pub reason: Option<Str>,
}

/// A question about a message that is shown under it.
#[derive(Clone)]
pub struct ConfirmAboutMessage {
    pub title: Str,
    pub description: Str,
    pub message: Rc<Message>,
    pub primary_text: Str,
    /// `primary` or `danger`.
    pub primary_variant: &'static str,
    /// A switch in the dialog, off at first; `on_primary` is told how it stands.
    pub toggle_switch: Option<Str>,
    pub on_primary: Rc<dyn Fn(bool)>,
    pub show_shift_bypass_confirmation_tip: bool,
}

/// `on_finish`: after the report was sent or given up.
#[derive(Clone)]
pub struct ReportMessage {
    pub message: Rc<Message>,
    pub on_finish: Option<Rc<dyn Fn()>>,
}

crate::slots! {
    pub MESSAGE_SEND_TOO_QUICK(MessageSendTooQuick);
    pub MESSAGE_SEND_FAILED(MessageSendFailed);
    pub ATTACHMENT_UPLOAD_CONNECTIVITY(());
    pub FILE_SIZE_TOO_LARGE(());
    pub TOO_MANY_ATTACHMENTS(());
    /// `showAttachmentPermissionDeniedModal`
    pub ATTACHMENT_PERMISSION_DENIED(Rc<Channel>);
    /// Of a channel, if it is one.
    pub MATURE_CONTENT_REJECTED(Option<Id>);
    /// Seconds.
    pub SLOWMODE_RATE_LIMITED(f64);
    pub FEATURE_TEMPORARILY_DISABLED(());
    /// Seconds, if known.
    pub MESSAGE_EDIT_TOO_QUICK(Option<f64>);
    /// Seconds, if known.
    pub PUBLISHED_MESSAGE_EDIT_LIMIT(Option<f64>);
    /// Seconds, if known.
    pub MESSAGE_CROSSPOST_LIMIT(Option<f64>);
    pub CONTENT_BLOCKED(());
    pub CONFIRM_ABOUT_MESSAGE(ConfirmAboutMessage);
    pub REPORT_MESSAGE(ReportMessage);
    /// `sanitizeTrackingUrl` of TrackingUrlSanitizer.ts: the address without what follows people; None: nothing to take away.
    pub SANITIZE_TRACKING_URL(Str) -> Option<Str>;
}
