// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/alerts/GenericErrorModalCommands.tsx

use super::generic_error_modal::GenericErrorModal;
use crate::awaiting::user_area::{push_modal, push_modal_to_portal_host};
use base::{texts, tr};
use view::prelude::*;

/// `content` gives title and text and is asked again when the language changes.
#[derive(Clone)]
pub struct GenericError {
    content: Callback<(), (Str, Str)>,
    data_flx: Option<Str>,
}
impl GenericError {
    pub fn new(content: impl Fn() -> (Str, Str) + 'static) -> Self {
        Self { content: Callback::new(move |()| content()), data_flx: None }
    }
    /// Titled "Something went wrong".
    pub fn message(message: impl Fn() -> Str + 'static) -> Self {
        Self::new(move || (tr!(texts::SOMETHING_WENT_WRONG), message()))
    }
    pub fn data_flx(mut self, name: &'static str) -> Self {
        self.data_flx = Some(Str::Static(name));
        self
    }
    pub fn show(self) {
        push_modal(move || self.render());
    }
    pub fn show_deferred(self) {
        view::set_timeout(0, move || self.show());
    }
    pub fn show_in_portal(self, portal_host: &HtmlElement) {
        if portal_host.is_connected() {
            push_modal_to_portal_host(move || self.render(), portal_host);
        }
    }
    fn render(&self) -> Node {
        let (title, message) = self.content.call(());
        jsx! { <GenericErrorModal title={title} message={message} dataFlx={self.data_flx.clone()} /> }
    }
}
