// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/components/modals/ShareThemeModal.tsx

//! A link to the quick CSS, to send to friends. Relay makes no such links, so this says that it failed,
//! as in the present window.

use base::tr;
use css::{SelectorModalStyles as selector_styles, ShareThemeModal as styles};
use host::http::{self, Error};
use icons::MagnifyingGlassIcon;
use serde_json::{json, Value};
use shared::recipient_list::{use_recipient_items, use_send_link_to_recipients, RecipientList};
use state::app::endpoints;
use state::runtime_config;
use std::future::Future;
use std::pin::Pin;
use ui::commands::{modal_commands, text_copy_commands};
use ui::components::form::Input;
use ui::components::spinner::Spinner;
use ui::dialogs::alerts::show_generic_error_modal;
use ui::dialogs::shared::CopyLinkSection;
use ui::dialogs::{modal, ModalSize};
use ui_base::theme::rem_from_px;
use view::prelude::*;

fn show_failure(error: Option<&Error>) {
    let has_code = |code| error.is_some_and(|error| error.has_code(code));
    let (title, message) = match () {
        () if has_code("FILE_SIZE_TOO_LARGE") => {
            (tr!("This theme is too large to share"), tr!("Your theme CSS is too large to share. Trim it down and try again."))
        }
        () if has_code("RATE_LIMITED") => (tr!("You're going too fast"), tr!("Please wait a moment and try again.")),
        () => (tr!("Couldn't create a theme link"), tr!("Something went wrong. Please try again in a moment.")),
    };
    show_generic_error_modal(Some(title), message);
}

async fn create_link(css: &str) -> Result<Str, Option<Error>> {
    let made: Value = http::post(endpoints::USER_THEMES).json(&json!({"css": css})).send().await.map_err(Some)?;
    let id = made["id"].as_str().filter(|id| !id.is_empty()).ok_or(None)?;
    let origin = untracked(|| runtime_config().web_app_endpoint());
    Ok(format!("{}/theme/{id}", origin.trim_end_matches('/')).into())
}

#[component]
fn ShareThemeModal(css: Str) -> Node {
    let link = use_state(|| None::<Str>);
    let loading = use_state(|| true);
    let search = use_state(Str::default);
    let recipients = use_recipient_items();
    use_effect(css.clone(), move || {
        loading.set(true);
        view::spawn(async move {
            match create_link(&css).await {
                Ok(made) => link.set(Some(made)),
                Err(error) => show_failure(error.as_ref()),
            }
            loading.set(false);
        });
    });
    let content = move || link.get().map(|link| format!("{}\n{link}", tr!("Check out my custom theme!")).into());
    let sending = use_send_link_to_recipients(content, None);
    let copy = Callback::new(move |()| -> Pin<Box<dyn Future<Output = bool>>> {
        Box::pin(async move {
            match link.get() {
                Some(link) => text_copy_commands::copy(&link, true).await,
                None => false,
            }
        })
    });
    let glass = jsx! {
        <MagnifyingGlassIcon size={rem_from_px(20.0)} weight="bold" className={selector_styles::searchIcon}
            data-flx="theme.share-theme-modal.magnifying-glass-icon" />
    };
    let set_search = move |typed: Str| search.set(typed);
    jsx! {
        <modal::Root size={ModalSize::Small} centered className={selector_styles::selectorRoot} data-flx="theme.share-theme-modal.modal-root">
            <modal::Header title={tr!("Share your theme")} data-flx="theme.share-theme-modal.modal-header">
                <div className={selector_styles::headerSearch} data-flx="theme.share-theme-modal.div">
                    <Input value={search.get()} onChange={move |event: AnyEvent| search.set(event.value().into())} placeholder={tr!("Search friends")}
                        leftIcon={glass} className={selector_styles::headerSearchInput} data-flx="theme.share-theme-modal.input.set-search-query" />
                </div>
            </modal::Header>
            <modal::Content className={selector_styles::selectorContent} data-flx="theme.share-theme-modal.modal-content">
                {if loading.get() {
                    jsx! {
                        <div className={styles::loadingContainer} data-flx="theme.share-theme-modal.loading-container"><Spinner /></div>
                    }
                } else {
                    jsx! {
                        <RecipientList recipients={recipients} sendingTo={sending.sending_to} sentTo={sending.sent_to} onSend={sending.send}
                            defaultButtonLabel={tr!("Send")} sentButtonLabel={tr!("Sent")} buttonClassName={styles::sendButton}
                            scrollerKey="share-theme-modal-friend-list-scroller" searchQuery={search.get()} onSearchQueryChange={set_search}
                            showSearchInput={false} />
                    }
                }}
            </modal::Content>
            <modal::Footer className={selector_styles::selectorFooter} data-flx="theme.share-theme-modal.modal-footer">
                <CopyLinkSection label={crate::said("Or copy the link:")} value={link.get().unwrap_or_default()} onCopy={copy} />
            </modal::Footer>
        </modal::Root>
    }
}

pub fn share_theme(css: Str) {
    if css.trim().is_empty() {
        return show_generic_error_modal(None, tr!("Add some CSS before sharing."));
    }
    modal_commands::push(move || jsx! { <ShareThemeModal css={&css} /> });
}
