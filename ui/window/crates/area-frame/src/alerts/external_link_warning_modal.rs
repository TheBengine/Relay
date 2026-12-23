// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/ExternalLinkWarningModal.tsx

use crate::awaiting::user_area::product_name;
use base::tr;
use css::ExternalLinkWarningModal as styles;
use host::log::Logger;
use icons::{WarningIcon, Weight};
use shared::open_external_url;
use ui::checkbox::{Checkbox, CheckboxSize};
use ui::commands::modal_commands;
use ui::dialogs::{modal, ModalSize};
use ui::i18n::Trans;
use ui::icons::directional_icons::ArrowRightIcon;
use ui::{Button, ButtonVariant};
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[component]
pub fn ExternalLinkWarningModal(url: Str) -> Node {
    let trusts = use_state(|| false);
    let initial_focus = use_ref(|| None::<HtmlElement>);
    let hostname: Str = web::Url::new(&url).map_or_else(|_| url.clone(), |url| url.hostname().into());
    let proceed = with!((url, hostname) move || {
        let (url, hostname, trusts) = (url.clone(), hostname.clone(), trusts.get());
        view::spawn(async move {
            if trusts {
                if let Err(error) = state::trusted_domain().add_trusted_domain(&hostname).await {
                    Logger::new("ExternalLinkWarningModal").error(format!("the site could not be trusted: {error}"));
                    return;
                }
            }
            open_external_url(&url);
            modal_commands::pop();
        });
    });
    let icon = jsx! { <ArrowRightIcon size={rem_from_px(16.0)} weight={Weight::Bold} data-flx="messaging.external-link-warning-modal.arrow-right-icon" /> };
    jsx! {
        <modal::Root size={ModalSize::Small} centered initialFocusRef={initial_focus} data-flx="messaging.external-link-warning-modal.modal-root">
            <modal::Header title={tr!("External link warning")} data-flx="messaging.external-link-warning-modal.modal-header" />
            <modal::Content data-flx="messaging.external-link-warning-modal.modal-content">
                <div className={styles::content} data-flx="messaging.external-link-warning-modal.content">
                    <div className={styles::iconContainer} data-flx="messaging.external-link-warning-modal.icon-container">
                        <div className={styles::iconCircle} data-flx="messaging.external-link-warning-modal.icon-circle">
                            <WarningIcon size={rem_from_px(24.0)} className={styles::warningIcon} weight={Weight::Fill}
                                data-flx="messaging.external-link-warning-modal.warning-icon" />
                        </div>
                        <div className={styles::textContainer} data-flx="messaging.external-link-warning-modal.text-container">
                            <p className={styles::title} data-flx="messaging.external-link-warning-modal.title">
                                {tr!("You are about to leave {productName}", productName = product_name())}
                            </p>
                            <p className={styles::description} data-flx="messaging.external-link-warning-modal.description">
                                <Trans>{tr!("External links can be dangerous. Be careful.")}</Trans>
                            </p>
                        </div>
                    </div>
                    <div className={styles::urlSection} data-flx="messaging.external-link-warning-modal.url-section">
                        <div className={styles::urlLabel} data-flx="messaging.external-link-warning-modal.url-label">
                            <Trans>{tr!("Destination URL:")}</Trans>
                        </div>
                        <div className={styles::urlBox} data-flx="messaging.external-link-warning-modal.url-box">
                            <p className={styles::urlText} data-flx="messaging.external-link-warning-modal.url-text">{url}</p>
                        </div>
                    </div>
                    <Checkbox checked={trusts.get()} onChange={move |checked: bool| trusts.set(checked)} size={CheckboxSize::SMALL}
                        data-flx="messaging.external-link-warning-modal.checkbox.trust-change">
                        <span className={styles::checkboxLabel} data-flx="messaging.external-link-warning-modal.checkbox-label">
                            <Trans>"Always trust "</Trans>
                            <strong data-flx="messaging.external-link-warning-modal.strong"><Trans>{hostname}</Trans></strong>
                            <Trans>" and skip this warning next time"</Trans>
                        </span>
                    </Checkbox>
                </div>
            </modal::Content>
            <modal::Footer data-flx="messaging.external-link-warning-modal.modal-footer">
                <Button onClick={modal_commands::pop} variant={ButtonVariant::Secondary} className={styles::button}
                    data-flx="messaging.external-link-warning-modal.button.cancel"><Trans>{tr!("Cancel")}</Trans></Button>
                <Button onClick={proceed} ref={initial_focus} variant={ButtonVariant::Primary} className={styles::button} rightIcon={icon}
                    data-flx="messaging.external-link-warning-modal.button.continue"><Trans>{tr!("Visit site")}</Trans></Button>
            </modal::Footer>
        </modal::Root>
    }
}
