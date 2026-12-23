// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/pip_overlay/{PiPHeader.tsx, PiPFooter.tsx, PiPOverlayContextMenu.tsx} and
// voice/components/dialogs/DisableScreenSharePiPConfirmModal.tsx. The button to hang up is left out: only shared screens are shown.

use crate::state::pip::pip;
use crate::state::voice_settings::{voice_settings, ViewSetting};
use base::tr;
use css::PiPOverlay as styles;
use icons::{ArrowLeftIcon, EyeIcon, PictureInPictureIcon, Weight};
use ::state::user::settings_utils::settings_constants::format_user_settings_path;
use ui::action_menu::{MenuGroup, MenuItem};
use ui::commands::modal_commands::{self, modal};
use ui::dialogs::{modal, ModalSize};
use ui::i18n::Trans;
use ui::{Button, ButtonVariant};
use ui_base::focus_ring::FocusRing;
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[component]
pub fn PiPHeader(channel_name: Str, on_return_to_call: Callback) -> Node {
    let click = move |event: MouseEvent| {
        event.stop_propagation();
        on_return_to_call.run();
    };
    jsx! {
        <div className={styles::headerGradient} data-flx="voice.pi-p-overlay.pi-p-overlay-inner.header-gradient">
            <div className={styles::headerContent} data-flx="voice.pi-p-overlay.pi-p-overlay-inner.header-content">
                <div className={styles::headerLeft} data-flx="voice.pi-p-overlay.pi-p-overlay-inner.header-left">
                    <FocusRing offset={-2}>
                        <button type="button" className={styles::returnToCallButton} onClick={click}
                            onPointerDown={|event: PointerEvent| event.stop_propagation()} aria-label={tr!("Back to call")}
                            data-flx="voice.pi-p-overlay.pi-p-overlay-inner.return-to-call-button">
                            <ArrowLeftIcon weight={Weight::Bold} className={styles::returnToCallIcon}
                                data-flx="voice.pi-p-overlay.pi-p-overlay-inner.return-to-call-icon" />
                            <span className={styles::returnToCallLabel} data-flx="voice.pi-p-overlay.pi-p-overlay-inner.return-to-call-label">
                                {channel_name}
                            </span>
                        </button>
                    </FocusRing>
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn PiPFooter(display_name: Str, viewer_count: usize) -> Node {
    jsx! {
        <div className={styles::footerGradient} data-flx="voice.pi-p-overlay.pi-p-overlay-inner.footer-gradient">
            <div className={styles::footerContent} data-flx="voice.pi-p-overlay.pi-p-overlay-inner.footer-content">
                <div className={styles::footerLeft} data-flx="voice.pi-p-overlay.pi-p-overlay-inner.footer-left">
                    <span className={styles::streamerName} data-flx="voice.pi-p-overlay.pi-p-overlay-inner.streamer-name">{display_name}</span>
                </div>
                <div className={styles::footerRight} data-flx="voice.pi-p-overlay.pi-p-overlay-inner.footer-right">
                    {(viewer_count > 0).then(|| jsx! {
                        <div className={styles::spectatorBadge} data-flx="voice.pi-p-overlay.pi-p-overlay-inner.spectator-badge">
                            <EyeIcon weight={Weight::Fill} className={styles::spectatorIcon}
                                data-flx="voice.pi-p-overlay.pi-p-overlay-inner.spectator-icon" />
                            <span data-flx="voice.pi-p-overlay.pi-p-overlay-inner.span">{viewer_count}</span>
                        </div>
                    })}
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn PiPOverlayContextMenu() -> Node {
    let icon = jsx! {
        <PictureInPictureIcon size={rem_from_px(16.0)} weight={Weight::Bold} data-flx="voice.pi-p-overlay.context-menu.disable-screen-share-pip.icon" />
    };
    jsx! {
        <MenuGroup>
            <MenuItem icon={icon} onClick={|| modal_commands::push(modal(|| jsx! { <DisableScreenSharePiPConfirmModal /> }))}>
                {tr!("Disable screen share picture-in-picture popouts")}
            </MenuItem>
        </MenuGroup>
    }
}

#[component]
fn DisableScreenSharePiPConfirmModal() -> Node {
    let initial_focus = use_ref(|| None::<HtmlElement>);
    let path = format_user_settings_path("voice_video", None);
    let confirm = || {
        voice_settings().set(ViewSetting::DisablePictureInPicture, true);
        pip().close();
        modal_commands::pop();
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} initialFocusRef={initial_focus} data-flx="voice.disable-screen-share-pi-p-confirm-modal.modal-root">
            <modal::Header title={tr!("Disable screen share picture-in-picture popouts?")} onClose={|| modal_commands::pop()}
                data-flx="voice.disable-screen-share-pi-p-confirm-modal.modal-header" />
            <modal::Content data-flx="voice.disable-screen-share-pi-p-confirm-modal.modal-content">
                <modal::ContentLayout data-flx="voice.disable-screen-share-pi-p-confirm-modal.modal-content-layout">
                    <modal::Description data-flx="voice.disable-screen-share-pi-p-confirm-modal.description">
                        <Trans>{tr!("This will close the current popout and stop screen share picture-in-picture popouts from opening automatically. You can turn them back on in {audioVideoSettingsPath}.", audioVideoSettingsPath = path)}</Trans>
                    </modal::Description>
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx="voice.disable-screen-share-pi-p-confirm-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={|| modal_commands::pop()} data-flx="voice.disable-screen-share-pi-p-confirm-modal.button.cancel">
                    {tr!("Cancel")}
                </Button>
                <Button variant={ButtonVariant::Primary} onClick={confirm} ref={initial_focus} data-flx="voice.disable-screen-share-pi-p-confirm-modal.button.confirm">
                    {tr!("Disable popouts")}
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}
