// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/modals/HideOwnCameraConfirmModal.tsx

use crate::state::voice_prompts::voice_prompts;
use crate::state::voice_settings::{voice_settings, ViewSetting};
use base::tr;
use css::HideOwnCameraConfirmModal as styles;
use ui::checkbox::{Checkbox, CheckboxSize};
use ui::commands::modal_commands;
use ui::dialogs::{modal, ModalSize};
use ui::i18n::Trans;
use ui::{Button, ButtonVariant};
use view::prelude::*;

#[component]
pub fn HideOwnCameraConfirmModal() -> Node {
    let dont_ask_again = use_state(|| false);
    let initial_focus = use_ref(|| None::<HtmlElement>);
    let confirm = move || {
        if dont_ask_again.get() {
            voice_prompts().set_skip_hide_own_camera_confirm(true);
        }
        voice_settings().set(ViewSetting::ShowMyOwnCamera, false);
        modal_commands::pop();
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} initialFocusRef={initial_focus} data-flx="voice.hide-own-camera-confirm-modal.modal-root">
            <modal::Header title={jsx! { <Trans>{tr!("Hide your own camera?")}</Trans> }} data-flx="voice.hide-own-camera-confirm-modal.modal-header" />
            <modal::Content data-flx="voice.hide-own-camera-confirm-modal.modal-content">
                <modal::ContentLayout data-flx="voice.hide-own-camera-confirm-modal.modal-content-layout">
                    <modal::Description data-flx="voice.hide-own-camera-confirm-modal.description">
                        <Trans>{tr!("Turning this off only hides your camera from your own view. Others in the call can still see your camera feed.")}</Trans>
                    </modal::Description>
                    <div className={styles::checkboxContainer} data-flx="voice.hide-own-camera-confirm-modal.checkbox-container">
                        <Checkbox checked={dont_ask_again.get()} onChange={move |on: bool| dont_ask_again.set(on)} size={CheckboxSize::SMALL}
                            data-flx="voice.hide-own-camera-confirm-modal.checkbox.set-dont-ask-again">
                            <span className={styles::checkboxLabel} data-flx="voice.hide-own-camera-confirm-modal.checkbox-label">
                                <Trans>{tr!("Don't ask me again")}</Trans>
                            </span>
                        </Checkbox>
                    </div>
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx="voice.hide-own-camera-confirm-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={|| modal_commands::pop()} data-flx="voice.hide-own-camera-confirm-modal.button.cancel">
                    {tr!("Cancel")}
                </Button>
                <Button variant={ButtonVariant::Primary} onClick={confirm} ref={initial_focus} data-flx="voice.hide-own-camera-confirm-modal.button.confirm">
                    {tr!("Hide")}
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}
