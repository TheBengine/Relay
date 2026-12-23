// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/components/modals/KeyboardModeIntroModal.tsx

use crate::awaiting::user_area::product_name;
use base::tr;
use css::KeyboardModeIntroModal as styles;
use ui::commands::modal_commands;
use ui::dialogs::{modal, ModalSize};
use ui::state::keyboard_mode;
use view::prelude::*;

/// Shown the first time somebody presses Tab.
#[component]
pub fn KeyboardModeIntroModal() -> Node {
    let close = use_callback((), |()| {
        keyboard_mode().set_intro_seen(true);
        modal_commands::pop();
    });
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} onClose={close.clone()} data-flx="input.keyboard-mode-intro-modal.modal-root">
            <modal::Header title={tr!("Keyboard mode")} onClose={close} data-flx="input.keyboard-mode-intro-modal.modal-header" />
            <modal::Content contentClassName={styles::content} data-flx="input.keyboard-mode-intro-modal.modal-content">
                <p className={styles::description} data-flx="input.keyboard-mode-intro-modal.description">
                    {tr!("You just pressed Tab. Keyboard mode is now on so you can navigate {productName} without a mouse.", productName = product_name())}
                </p>
                <ul className={styles::tips} data-flx="input.keyboard-mode-intro-modal.tips">
                    <li className={styles::tip} data-flx="input.keyboard-mode-intro-modal.tip">
                        <div className={styles::keys} aria-hidden="true" data-flx="input.keyboard-mode-intro-modal.keys">
                            <kbd className={styles::kbd} data-flx="input.keyboard-mode-intro-modal.kbd">{tr!("Tab")}</kbd>
                            <span className={styles::separator} data-flx="input.keyboard-mode-intro-modal.separator">{tr!("or")}</span>
                            <kbd className={styles::kbd} data-flx="input.keyboard-mode-intro-modal.kbd--2">{tr!("Shift")}</kbd>
                            <span className={styles::separator} data-flx="input.keyboard-mode-intro-modal.separator--2">"+"</span>
                            <kbd className={styles::kbd} data-flx="input.keyboard-mode-intro-modal.kbd--3">{tr!("Tab")}</kbd>
                        </div>
                        <p className={styles::tipText} data-flx="input.keyboard-mode-intro-modal.tip-text">
                            {tr!("Navigate buttons, inputs, and links.")}
                        </p>
                    </li>
                    <li className={styles::tip} data-flx="input.keyboard-mode-intro-modal.tip--2">
                        <div className={styles::keys} aria-hidden="true" data-flx="input.keyboard-mode-intro-modal.keys--2">
                            <kbd className={styles::kbd} data-flx="input.keyboard-mode-intro-modal.kbd--4">"↑"</kbd>
                            <kbd className={styles::kbd} data-flx="input.keyboard-mode-intro-modal.kbd--5">"↓"</kbd>
                        </div>
                        <p className={styles::tipText} data-flx="input.keyboard-mode-intro-modal.tip-text--2">
                            {tr!("Navigate messages and actions in chat.")}
                        </p>
                    </li>
                    <li className={styles::tip} data-flx="input.keyboard-mode-intro-modal.tip--3">
                        <div className={styles::keys} aria-hidden="true" data-flx="input.keyboard-mode-intro-modal.keys--3">
                            <kbd className={styles::kbd} data-flx="input.keyboard-mode-intro-modal.kbd--6">{tr!("Ctrl")}</kbd>
                            <kbd className={styles::kbd} data-flx="input.keyboard-mode-intro-modal.kbd--7">"/"</kbd>
                        </div>
                        <p className={styles::tipText} data-flx="input.keyboard-mode-intro-modal.tip-text--3">
                            {tr!("Open the keybind list for quick actions.")}
                        </p>
                    </li>
                </ul>
            </modal::Content>
        </modal::Root>
    }
}
