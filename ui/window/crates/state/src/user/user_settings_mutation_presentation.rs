// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/UserSettingsMutationPresentation.ts

use crate::slots::{ErrorDialogIn, ERROR_DIALOG_IN};
use base::{texts, Str};
use host::http::Error;
use std::cell::Cell;
use std::future::Future;
use std::rc::Rc;

/// Runs changes of the settings and shows, in `portal_host`, that one failed, unless its place on the screen is gone by then.
#[derive(Clone)]
pub struct UserSettingsMutationPresentationOwner {
    disposed: Rc<Cell<bool>>,
    account_key: Option<Str>,
    portal_host: web_sys::HtmlElement,
}

impl UserSettingsMutationPresentationOwner {
    pub fn new(account_key: Option<Str>, portal_host: web_sys::HtmlElement) -> Self {
        Self { disposed: Rc::default(), account_key, portal_host }
    }

    pub fn settle(&self, mutation: impl Future<Output = Result<(), Error>> + 'static) {
        if self.disposed.get() {
            return;
        }
        let this = self.clone();
        view::spawn(async move {
            if mutation.await.is_err() {
                this.present_failure();
            }
        });
    }

    pub fn dispose(&self) {
        self.disposed.set(true);
    }

    fn present_failure(&self) {
        if self.disposed.get() || rx::untracked(|| host::session::session().account_key()) != self.account_key {
            return;
        }
        ERROR_DIALOG_IN.call(ErrorDialogIn {
            title: texts::SOMETHING_WENT_WRONG.into(),
            message: texts::TRY_AGAIN_IN_A_MOMENT.into(),
            portal_host: self.portal_host.clone(),
        });
    }
}
