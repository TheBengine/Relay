// SPDX-License-Identifier: AGPL-3.0-or-later

use base::Str;
use std::rc::Rc;

/// A short message at the edge of the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    /// `success`, `error` or `info`.
    pub kind: &'static str,
    pub text: Str,
}

/// A question with a button that does it.
#[derive(Clone)]
pub struct Confirm {
    pub title: Str,
    pub description: Str,
    pub primary_text: Str,
    /// `primary` or `danger`.
    pub primary_variant: &'static str,
    pub on_primary: Rc<dyn Fn()>,
}

/// Something did not work.
#[derive(Clone, Debug, PartialEq)]
pub struct ErrorDialog {
    pub title: Str,
    pub message: Str,
}

crate::slots! {
    pub TOAST(Toast);
    pub CONFIRM(Confirm);
    pub ERROR_DIALOG(ErrorDialog);
    /// A sound by its name in the source.
    pub PLAY_SOUND(Str);
    /// Goes to a path of the router (`RouterUtils.transitionTo`).
    pub NAVIGATE(Str);
    /// The name that stands first in the title of the page (`setDocumentTitleProductName`).
    pub DOCUMENT_TITLE_PRODUCT_NAME(Str);
    /// The font faces of a script: `non-latin`, `sc`, `tc`, `jp` or `kr`. Asked once for each.
    pub LOAD_SCRIPT_FONT(&'static str);
}
