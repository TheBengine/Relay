// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/settings/voice/VideoSections.tsx (SoundsSection)

use super::video_sections::use_kept;
use crate::relay::components::relay_controls::{choice, said, ChoiceRow, FieldError, Note, SliderRow};
use css::RelaySettings as styles;
use serde::Deserialize;
use serde_json::{json, Value};
use ui::components::form::Switch;
use ui::dialogs::shared::SettingsSection;
use ui::{Button, ButtonVariant};
use view::prelude::*;

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct SoundEvent {
    id: Str,
    label: Str,
    /// One of the library, or `None` for the default.
    sound: Option<Str>,
    default_name: Str,
    unavailable: bool,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Group {
    title: Str,
    events: Vec<SoundEvent>,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
struct LibrarySound {
    id: Str,
    name: Str,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Sounds {
    enabled: bool,
    /// 0 to 1.
    volume: f64,
    groups: Vec<Group>,
    library: Vec<LibrarySound>,
    #[serde(default)]
    problem: Option<Str>,
}

/// The sounds of calls and notifications. The core plays them, from its own library.
#[component]
pub fn SoundsSection(id: Str) -> Node {
    // A chosen file is copied by the core, which then tells `audio`.
    let kept = use_kept::<Sounds>("sounds.get", Some("audio"));
    let error = kept.error.get();
    let Some(sounds) = kept.value.get() else { return jsx! { <FieldError error={error} /> } };
    let patch = move |change: Value| kept.change("sounds.patch", change);
    let event_row = |event: &SoundEvent| {
        let SoundEvent { id, label, sound, default_name, unavailable } = event.clone();
        let options = std::iter::once(choice(Str::default(), format!("Default · {default_name}").into()))
            .chain(sounds.library.iter().map(|sound| choice(sound.id.clone(), sound.name.clone())));
        let of_event = json!({"event": id.clone()});
        let choose = with!((id) move |sound: Str| patch(json!({"events": { id.as_str(): (!sound.is_empty()).then_some(sound) }})));
        let preview = with!((of_event) move || {
            let params = of_event.clone();
            view::spawn(async move {
                if let Err(refused) = host::relay::invoke::<Value>("sounds.preview", &params).await {
                    kept.error.set(Some(refused));
                }
            });
        });
        jsx! {
            <div key={id.clone()} className={styles::listRow}>
                <div className={styles::listRowMain}>
                    <ChoiceRow id={format!("sound-{id}")} label={label} value={sound.unwrap_or_default()} options={options.collect::<Vec<_>>()} onChange={choose} />
                    {unavailable.then(|| jsx! {
                        <span className={styles::fieldError}>{said("This sound is unavailable. Relay will use the default until you choose a replacement.")}</span>
                    })}
                </div>
                <Button small variant={ButtonVariant::Secondary} onClick={preview}>{said("Preview")}</Button>
                <Button small variant={ButtonVariant::Secondary} onClick={move || kept.change("sounds.import", of_event.clone())}>{said("Choose WAV…")}</Button>
            </div>
        }
    };
    let groups = sounds.groups.iter().map(|group| jsx! {
        <div key={group.title.clone()} className={styles::stack}>
            <div className={styles::cardTitle}>{group.title.clone()}</div>
            {group.events.iter().map(event_row).collect::<Vec<_>>()}
        </div>
    });
    jsx! {
        <SettingsSection id={id} title={said("Sounds")} description={said("Make every notification and call sound your own.")}>
            <div className={styles::stack}>
                <Switch label={said("Enable Sounds")} description={said("Play event sounds. Notification rules and Do Not Disturb still apply.")}
                    value={sounds.enabled} onChange={move |on: bool| patch(json!({"enabled": on}))} />
                <SliderRow id="sounds-volume" label={said("Master volume")} value={sounds.volume} min={0.0} max={1.0} step={0.05} scale={100.0} unit="%"
                    factoryDefault={0.25} onChange={move |volume: f64| patch(json!({"volume": volume}))} />
                {sounds.problem.clone().map(|problem| jsx! {
                    <p className={styles::fieldError}>{format!("Some saved sounds could not be loaded: {problem}")}</p>
                })}
                <Note>{said("Choose a built-in sound or import your own WAV file, up to 5 seconds and 10 MB. Imported sounds are copied into Relay, so moving the original file is fine.")}</Note>
                {groups.collect::<Vec<_>>()}
                <FieldError error={error} />
            </div>
        </SettingsSection>
    }
}
