// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/modals/SoundSetupModal.tsx

use crate::relay::components::relay_controls::{FieldError, LevelMeter, Note};
use crate::relay::settings::voice::voice_sections::{listen_label, listen_variant, sound_setup_done, InputOutputSection};
use crate::relay::state::relay_audio_settings::relay_audio;
use css::RelaySettings as styles;
use serde_json::json;
use ui::commands::modal_commands;
use ui::dialogs::{modal, ModalSize};
use ui::radio_group::{RadioGroup, RadioOption};
use ui::{Button, ButtonVariant, Trans};
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Devices,
    Listen,
    Mode,
}

/// "Set up your sound": pick devices, hear yourself, choose how you transmit. Offered before the first call.
#[component]
pub fn SoundSetupModal(on_finished: Callback<()>) -> Node {
    let audio = relay_audio();
    let step = use_state(|| Step::Devices);
    use_effect((), move || {
        audio.open();
        move || audio.close()
    });
    // A voice join waits for this dialog, so every way out of it must answer: Done and Skip here, the close
    // button and Escape when the dialog goes away.
    let answered = use_ref(|| false);
    use_effect((), with!((on_finished) move || move || {
        if !answered.replace(true) {
            view::spawn(sound_setup_done(false));
            on_finished.run();
        }
    }));
    let finish = move |save: bool| {
        if answered.replace(true) {
            return;
        }
        let on_finished = on_finished.clone();
        view::spawn(async move {
            if save {
                audio.save().await;
            }
            if untracked(|| audio.listening()) {
                audio.stop_listening().await;
            }
            sound_setup_done(save).await;
            modal_commands::pop();
            on_finished.run();
        });
    };

    let shown = audio.snapshot().zip(audio.catalog()).map(|(snapshot, catalog)| match step.get() {
        Step::Devices => jsx! {
            <>
                <modal::Description><Trans>"Choose the microphone and headphones you use for calls."</Trans></modal::Description>
                <InputOutputSection snapshot={snapshot} catalog={catalog} />
            </>
        },
        Step::Listen => {
            let listening = audio.listening();
            jsx! {
                <div className={styles::stack}>
                    <modal::Description>
                        <Trans>"Put on headphones and talk normally. You hear yourself the way others will. Nothing is sent."</Trans>
                    </modal::Description>
                    <Button variant={listen_variant(listening)} onClick={move || audio.toggle_listening()} data-flx="relay.sound-setup.listen">
                        <Trans>{listen_label(listening)}</Trans>
                    </Button>
                    {audio.meter().map(|meter| jsx! { <LevelMeter level={meter.level} marker={meter.open_level} /> })}
                    <Note><Trans>"Aim for the green bar to move when you speak and stay short of the right edge."</Trans></Note>
                    <FieldError error={audio.error()} />
                </div>
            }
        }
        Step::Mode => {
            let options = catalog.transmission.iter().map(|option| {
                RadioOption::new(option.value.clone(), option.label.clone()).desc(option.description.clone().unwrap_or_default())
            });
            jsx! {
                <>
                    <modal::Description><Trans>"How should Relay know when you are talking?"</Trans></modal::Description>
                    <RadioGroup options={options.collect::<Vec<_>>()} value={snapshot.draft.text("transmission")}
                        onChange={move |value: Str| audio.set(json!({"transmission": value}))} />
                </>
            }
        }
    });
    jsx! {
        <modal::Root size={ModalSize::Medium} centered data-flx="relay.sound-setup.root">
            <modal::Header title={jsx! { <Trans>"Set up your sound"</Trans> }} data-flx="relay.sound-setup.header" />
            <modal::Content data-flx="relay.sound-setup.content"><modal::ContentLayout>{shown}</modal::ContentLayout></modal::Content>
            <modal::Footer data-flx="relay.sound-setup.footer">
                <Button variant={ButtonVariant::Secondary} onClick={with!((finish) move || finish(false))} data-flx="relay.sound-setup.skip"><Trans>"Skip"</Trans></Button>
                {if step.get() == Step::Mode {
                    jsx! {
                        <Button onClick={move || finish(true)} submitting={audio.busy()} data-flx="relay.sound-setup.done"><Trans>"Done"</Trans></Button>
                    }
                } else {
                    let next = if step.get() == Step::Devices { Step::Listen } else { Step::Mode };
                    jsx! { <Button onClick={move || step.set(next)} data-flx="relay.sound-setup.next"><Trans>"Next"</Trans></Button> }
                }}
            </modal::Footer>
        </modal::Root>
    }
}
