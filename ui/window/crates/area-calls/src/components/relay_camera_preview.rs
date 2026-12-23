// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/voice/components/RelayCameraPreview.tsx

use crate::engine::own_media::set_camera_enabled;
use crate::relay::call_state::relay_call_state;
use base::tr;
use host::log::Logger;
use ui::commands::modal_commands::{self, modal};
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant};
use view::prelude::*;

const LOGGER: Logger = Logger::new("RelayCameraPreview");

/// Relay opens the camera outside the page: there is no picture before it is on.
#[component]
pub fn RelayCameraPreview() -> Node {
    let busy = use_state(|| false);
    let is_on = relay_call_state().camera();
    let toggle = move || {
        if busy.get() {
            return;
        }
        busy.set(true);
        view::spawn(async move {
            match set_camera_enabled(!is_on, None, true).await {
                Ok(()) => modal_commands::pop(),
                Err(error) => LOGGER.error(format!("Failed to toggle camera: {error}")),
            }
            busy.set(false);
        });
    };
    let hint = if is_on {
        tr!("Your camera is on. You see yourself as a tile in the call.")
    } else {
        tr!("Relay opens the camera chosen in Voice & video settings. Once it is on, you see yourself as a tile in the call.")
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} onClose={|| modal_commands::pop()} data-flx="relay.camera-preview.root">
            <modal::Header title={tr!("Camera")} data-flx="relay.camera-preview.header" />
            <modal::Content data-flx="relay.camera-preview.content"><p data-flx="relay.camera-preview.hint">{hint}</p></modal::Content>
            <modal::Footer data-flx="relay.camera-preview.footer">
                <Button variant={ButtonVariant::Secondary} onClick={|| modal_commands::pop()} data-flx="relay.camera-preview.close">
                    {tr!("Close")}
                </Button>
                <Button submitting={busy.get()} onClick={toggle} data-flx="relay.camera-preview.toggle">
                    {if is_on { tr!("Turn off camera") } else { tr!("Turn on camera") }}
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}

pub fn open() {
    modal_commands::push(modal(|| jsx! { <RelayCameraPreview /> }));
}
