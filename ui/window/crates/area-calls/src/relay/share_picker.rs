// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/voice/components/RelaySharePicker.tsx, RelayShareSources.ts, and the cards of
// fluxer_app/src/features/voice/components/modals/screen_share_picker_modal/{PickerGrid.tsx, PickerCardButton.tsx}

// Cards of capture devices, with their moving picture, never show: Relay shares windows and screens.

use super::call_state::relay_call_state;
use crate::engine::own_media::{start_screen_share, RelayScreenChoice};
use base::{tr, Str};
use css::ScreenSharePickerModal as styles;
use icons::{AppWindowIcon, Icon, IconRef, MonitorIcon, Weight};
use serde_json::{json, Value};
use ui::commands::modal_commands::{self, modal};
use ui::components::form::Switch;
use ui::dialogs::{modal, ModalSize};
use ui::segmented_tabs::{SegmentedTab, SegmentedTabs};
use ui::Button;
use ui_base::focus_ring::FocusRing;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PickerMode {
    Start,
    Switch,
}

#[derive(Clone, PartialEq, Debug)]
struct Source {
    id: Str,
    name: Str,
    thumbnail: Option<Str>,
    app_icon: Option<Str>,
}
#[derive(Clone, PartialEq, Debug, Default)]
struct Sources {
    windows: Vec<Source>,
    screens: Vec<Source>,
}

/// Only pictures Relay made; never an address elsewhere.
fn picture(value: Option<&Value>) -> Option<Str> {
    value.and_then(Value::as_str).filter(|url| url.starts_with("data:image/")).map(|url| url.to_owned().into())
}
/// The sound of an application comes only with a window.
fn is_window(id: &str) -> bool {
    id.starts_with("window:")
}

impl Sources {
    fn read(answer: &Value) -> Self {
        let mut sources = Self::default();
        for entry in answer.as_array().into_iter().flatten() {
            let text = |name: &str| entry.get(name).and_then(Value::as_str).map(|text| Str::from(text.to_owned()));
            let (Some(id), Some(name)) = (text("id"), text("name")) else { continue };
            let list = match id.as_str() {
                window if is_window(window) => &mut sources.windows,
                screen if screen.starts_with("screen:") => &mut sources.screens,
                _ => continue,
            };
            let (thumbnail, app_icon) = (picture(entry.get("thumbnailDataUrl")), picture(entry.get("appIconDataUrl")));
            list.push(Source { id, name, thumbnail, app_icon });
        }
        sources
    }
    /// The pictures come after the list, as Relay takes them.
    fn add_thumbnails(&mut self, event: &Value) {
        if event.get("type").and_then(Value::as_str) != Some("thumbnails") {
            return;
        }
        for item in event.get("items").and_then(Value::as_array).into_iter().flatten() {
            let (Some(id), Some(url)) = (item.get("id").and_then(Value::as_str), picture(item.get("thumbnailDataUrl"))) else { continue };
            for source in self.windows.iter_mut().chain(&mut self.screens).filter(|source| source.id == id) {
                source.thumbnail = Some(url.clone());
            }
        }
    }
}

#[component]
fn PickerCardButton(source: Source, placeholder_icon: IconRef, is_pending: bool, is_any_pending: bool, is_selected: bool, on_select: Callback) -> Node {
    let share = tr!("Share");
    let preview = match &source.thumbnail {
        Some(url) => jsx! {
            <img src={url} alt="" className={styles::previewImage} draggable={false} data-flx="voice.screen-share-picker-modal.preview-image" />
        },
        None => jsx! {
            <div className={styles::previewPlaceholder} data-flx="voice.screen-share-picker-modal.preview-placeholder">
                <Icon icon={placeholder_icon} className={styles::previewIcon} weight={Weight::Bold} data-flx="voice.screen-share-picker-modal.preview-icon" />
            </div>
        },
    };
    let badge = match &source.app_icon {
        Some(url) => jsx! {
            <img src={url} alt="" draggable={false} className={styles::cardSourceIconImage}
                data-flx="voice.screen-share-picker-modal.card-source-icon-image" />
        },
        None => jsx! { <Icon icon={placeholder_icon} weight={Weight::Bold} data-flx="voice.screen-share-picker-modal.card-source-icon" /> },
    };
    jsx! {
        <FocusRing offset={-2} data-flx="voice.screen-share-picker-modal.focus-ring">
            <button type="button" className={cx![styles::card, (is_pending, styles::cardPending), (is_selected, styles::cardSelected)]}
                onClick={move |_: MouseEvent| on_select.run()} disabled={is_any_pending} aria-label={format!("{share}: {}", source.name)}
                data-flx="voice.screen-share-picker-modal.card.button">
                <div className={styles::preview} data-flx="voice.screen-share-picker-modal.preview">
                    {preview}
                    <span className={styles::previewOverlay} aria-hidden={true}
                        data-flx="voice.screen-share-picker-modal.picker-card-button.picker-card-preview.preview-overlay">
                        <span className={styles::previewAction}
                            data-flx="voice.screen-share-picker-modal.picker-card-button.picker-card-preview.preview-action">
                            {&share}
                        </span>
                    </span>
                </div>
                <div className={styles::cardBody} data-flx="voice.screen-share-picker-modal.card-body">
                    <span className={styles::cardSourceIcon} aria-hidden={true}
                        data-flx="voice.screen-share-picker-modal.picker-card-button.picker-card-body.card-source-icon">
                        {badge}
                    </span>
                    <div className={styles::cardTitle} data-flx="voice.screen-share-picker-modal.card-title">{&source.name}</div>
                </div>
            </button>
        </FocusRing>
    }
}

#[component]
pub fn RelaySharePicker(mode: PickerMode) -> Node {
    let sources = use_state(|| None::<Sources>);
    let failed = use_state(|| false);
    let on_windows = use_state(|| true);
    let selected = use_state(|| None::<Str>);
    let defaults = relay_call_state().share();
    let application_audio = use_state(|| defaults.application_audio);
    let layered = use_state(|| defaults.layered);
    let hardware = relay_call_state().hardware_screen();
    let starting = use_state(|| false);
    let share_error = use_state(|| None::<Str>);
    use_effect((), move || {
        if !host::relay::is_connected() {
            failed.set(true);
            return None;
        }
        let topic = host::relay::on_topic("call", move |event| {
            if sources.get().is_some() {
                sources.update(|sources| sources.iter_mut().for_each(|sources| sources.add_thumbnails(event)));
            }
        });
        view::spawn(async move {
            match host::relay::invoke::<Value>("devices.screens", &json!({ "thumbnails": true })).await {
                Ok(answer) => {
                    let next = Sources::read(&answer);
                    if next.windows.is_empty() && !next.screens.is_empty() {
                        on_windows.set(false);
                    }
                    sources.set(Some(next));
                }
                Err(_) => failed.set(true),
            }
        });
        Some(move || drop(topic))
    });
    let share = Callback::new(move |source: Option<Str>| {
        let Some(source) = source.filter(|_| !starting.get()) else { return };
        starting.set(true);
        share_error.set(None);
        let choice = RelayScreenChoice {
            source_id: source.to_string(),
            application_audio: is_window(&source) && application_audio.get(),
            layered: !hardware && layered.get(),
        };
        view::spawn(async move {
            // A new start takes the place of the share that runs.
            match start_screen_share(choice).await {
                Ok(()) => modal_commands::pop(),
                Err(error) if error.message.is_empty() => share_error.set(Some("Relay could not start screen sharing.".into())),
                Err(error) => share_error.set(Some(error.message)),
            }
            starting.set(false);
        });
    });
    let title = tr!("Share your screen");
    let audio_allowed = selected.get().map_or(on_windows.get(), |source| is_window(&source));
    let tab = |id: &'static str, label: Str| SegmentedTab { id: id.into(), label, icon: Node::Empty };
    let cards = with!((share) move || {
        let icon = if on_windows.get() { AppWindowIcon::ICON } else { MonitorIcon::ICON };
        let shown = sources.get().map(|all| if on_windows.get() { all.windows } else { all.screens }).unwrap_or_default();
        let chosen = selected.get();
        shown.into_iter().map(|source| {
            let id = source.id.clone();
            let is_selected = chosen.as_ref() == Some(&id);
            jsx! {
                <PickerCardButton key={id.clone()} source={source} placeholderIcon={icon} isPending={starting.get() && is_selected}
                    isAnyPending={starting.get() && chosen.is_some()} isSelected={is_selected}
                    onSelect={with!((share, id) move || {
                        selected.set(Some(id.clone()));
                        share.call(Some(id.clone()));
                    })} />
            }
        }).collect::<Vec<_>>()
    });
    let alert = |text: Str, which: &'static str| jsx! { <p role="alert" data-flx={which}>{text}</p> };
    jsx! {
        <modal::Root size={ModalSize::Large} centered={true} onClose={|| modal_commands::pop()} data-flx="relay.share-picker.root">
            <modal::Header title={&title} data-flx="relay.share-picker.header" />
            <modal::Content data-flx="relay.share-picker.content">
                <SegmentedTabs ariaLabel={title.clone()} tabs={vec![tab("apps", tr!("Applications")), tab("displays", tr!("Screens"))]}
                    selectedTab={if on_windows.get() { "apps" } else { "displays" }}
                    onTabChange={move |next: Str| {
                        on_windows.set(next == "apps");
                        selected.set(None);
                    }} />
                // Above the pictures, because a click on one starts the share.
                <Switch label={tr!("Share application sound")}
                    description={tr!("Only the sound of the window you share. Your voice and other apps are not included.")}
                    value={audio_allowed && application_audio.get()} disabled={!audio_allowed}
                    onChange={move |on: bool| application_audio.set(on)} data-flx="relay.share-picker.application-audio" />
                {if failed.get() {
                    alert(tr!("Relay could not list your screens and windows."), "relay.share-picker.error")
                } else {
                    jsx! { <div className={styles::grid} data-flx="voice.screen-share-picker-modal.grid">{cards()}</div> }
                }}
                <Switch label={tr!("Adapt to slow connections")}
                    description={if hardware {
                        tr!("Needs Automatic encoding, which you choose in Voice & video.")
                    } else {
                        tr!("Viewers on slow connections get a smaller picture instead of stutter. Uses more of this PC's processor.")
                    }}
                    disabled={hardware} value={!hardware && layered.get()} onChange={move |on: bool| layered.set(on)}
                    data-flx="relay.share-picker.layered" />
                {share_error.get().map(|error| alert(error, "relay.share-picker.share-error"))}
            </modal::Content>
            <modal::Footer data-flx="relay.share-picker.footer">
                <Button disabled={selected.get().is_none()} submitting={starting.get()} onClick={move || share.call(selected.get())}
                    data-flx="relay.share-picker.go-live">
                    {if mode == PickerMode::Switch { tr!("Switch") } else { tr!("Go Live") }}
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}

/// `openRelaySharePicker`
pub fn open(mode: PickerMode) {
    modal_commands::push(modal(move || jsx! { <RelaySharePicker mode={mode} /> }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_windows_and_screens_with_pictures_of_relay() {
        let mut sources = Sources::read(&json!([
            { "id": "window:1", "name": "Notes", "thumbnailDataUrl": "https://elsewhere/x.png" },
            { "id": "screen:0", "name": "Screen 1", "thumbnailDataUrl": "data:image/png;base64,AA" },
            { "id": "camera:0", "name": "Camera" },
            { "id": "window:2" },
        ]));
        assert_eq!((sources.windows.len(), sources.screens.len()), (1, 1));
        assert_eq!((sources.windows[0].thumbnail.is_none(), sources.screens[0].thumbnail.is_some()), (true, true));
        sources.add_thumbnails(&json!({ "type": "thumbnails", "items": [{ "id": "window:1", "thumbnailDataUrl": "data:image/png;base64,BB" }] }));
        assert_eq!(sources.windows[0].thumbnail.as_deref(), Some("data:image/png;base64,BB"));
    }
}
