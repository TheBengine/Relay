//! The Storage panel (`panel: "storage"`, row R52): where Relay keeps
//! messages, keys, hosted servers and settings on this PC. The relay-web form
//! of the egui Data location page (`data_location_ui.rs`), on the same
//! `crate::data_location` functions: a folder is checked in the background,
//! a move is only scheduled (it runs at the next start), and the old copy is
//! deleted only after a confirmation.

use crate::data_location::{self as location, Bootstrap, Place};
use eframe::egui;
use crate::relay_web::panel::{Action, Block, Field, PanelView, Section, Variant};
use relay_fluxer_bridge::relay_host::ApiError;
use serde_json::Value;
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc;

pub(super) const PANEL: &str = "storage";

enum Done {
    /// The folder chooser closed (None: cancelled).
    Picked(Option<PathBuf>),
    Checked(Result<(Place, u64), String>),
    Deleted(Result<(), String>),
}

#[derive(Default)]
struct Storage {
    record: Option<Result<Bootstrap, String>>,
    allow_removable: bool,
    /// A destination that passed every check, with the size to copy.
    ready: Option<(Place, u64)>,
    notice: Option<(bool, String)>,
    job: Option<mpsc::Receiver<Done>>,
}

thread_local! {
    static STORAGE: RefCell<Storage> = RefCell::new(Storage::default());
}

impl Storage {
    fn reload(&mut self, defaults: &location::DefaultFolders) {
        self.record = Some(location::load(&defaults.bootstrap()));
    }

    fn finish(&mut self, defaults: &location::DefaultFolders, result: Result<(), String>, ok: &str) {
        self.notice = Some(match result {
            Ok(()) => (true, ok.to_owned()),
            Err(error) => (false, error),
        });
        self.reload(defaults);
    }

    fn spawn(&mut self, wake: egui::Context, work: impl FnOnce() -> Done + Send + 'static) {
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(work());
            wake.request_repaint();
        });
        self.job = Some(receiver);
    }

    fn check(&mut self, wake: egui::Context, defaults: &location::DefaultFolders, boot: &Bootstrap, folder: Option<PathBuf>) {
        self.ready = None;
        self.notice = None;
        let (defaults, boot, allow) = (defaults.clone(), boot.clone(), self.allow_removable);
        self.spawn(wake, move || {
            Done::Checked((|| {
                let needed = location::size_of(&boot.active, &defaults)?;
                let probe = location::SystemProbe;
                let place = match folder {
                    Some(folder) => {
                        location::validate_folder(&folder, allow, needed, &defaults, &boot, &probe, false)?;
                        location::new_folder_place(folder, allow)
                    }
                    None => {
                        location::validate_default(needed, &defaults, &boot, &probe)?;
                        Place::Default
                    }
                };
                Ok((place, needed))
            })())
        });
    }

    fn boot(&mut self, defaults: &location::DefaultFolders) -> Option<Bootstrap> {
        if self.record.is_none() {
            self.reload(defaults);
        }
        self.record.clone().and_then(Result::ok)
    }
}

/// The view, as `data_location_ui::Panel::show` draws it.
pub(super) fn get() -> PanelView {
    let mut section = Section::new(
        "relay-storage",
        "Data location",
        Some("Where Relay keeps messages, encryption keys, servers you host and settings on this PC."),
    );
    let Some(defaults) = location::managed() else {
        section.blocks.push(Block::Note {
            text: "This window uses a separate profile (--profile-dir or a storage override), so its data location is fixed. Change the location from your normal Relay.".into(),
        });
        return PanelView { sections: vec![section], ..Default::default() };
    };
    STORAGE.with(|cell| {
        let mut storage = cell.borrow_mut();
        if storage.record.is_none() {
            storage.reload(defaults);
        }
        fill(&storage, &mut section);
    });
    PanelView { sections: vec![section], ..Default::default() }
}

fn fill(storage: &Storage, section: &mut Section) {
    let boot = match &storage.record {
        Some(Ok(boot)) => boot,
        Some(Err(error)) => {
            section.blocks.push(Block::Error { text: error.clone() });
            section.actions.push(Action::new("reload", "Try again", Variant::Secondary));
            return;
        }
        None => return,
    };
    let busy = storage.job.is_some();
    section.blocks.push(Block::Text { text: format!("Current location: {}", boot.active.describe()) });
    if let Some(outcome) = &boot.last_result {
        section.blocks.push(if outcome.ok {
            Block::Success { text: outcome.message.clone() }
        } else {
            Block::Error { text: outcome.message.clone() }
        });
        section.actions.push(Action::new("dismiss", "Dismiss", Variant::Secondary));
    }
    if let Some((ok, text)) = &storage.notice {
        if !text.is_empty() {
            section.blocks.push(if *ok { Block::Success { text: text.clone() } } else { Block::Error { text: text.clone() } });
        }
    }
    if busy {
        section.blocks.push(Block::Status { text: "Working…".into(), busy: true });
    }
    if let Some(pending) = &boot.pending {
        section.blocks.push(Block::Text {
            text: format!(
                "Relay will copy your data to {} the next time it starts, check every file against the original, then switch. Your current data stays where it is. Quit Relay (including servers hosted on this PC) and start it again to move now.",
                pending.target.describe()
            ),
        });
        section.actions.push(Action::new("cancel_move", "Cancel move", Variant::Secondary).enabled(!busy));
        return;
    }
    if let Some(previous) = &boot.previous {
        section.blocks.push(Block::Text {
            text: format!(
                "The old copy is still in {}. Delete it when Relay works as expected. Until then you can move back; Relay then copies your current data there.",
                previous.describe()
            ),
        });
        section.actions.push(
            Action::new("delete_old", "Delete old copy…", Variant::Danger)
                .enabled(!busy)
                .confirm(
                    "Delete the old copy?",
                    "Delete the old copy permanently? This cannot be undone.",
                    "Delete permanently",
                    None,
                ),
        );
        section.actions.push(Action::new("move_back", "Move back", Variant::Secondary).enabled(!busy));
        section.actions.push(Action::new("forget_old", "Forget old copy (keep files)", Variant::Secondary).enabled(!busy));
        return;
    }
    section.fields.push(Field::check(
        "allow_removable",
        "Allow a removable or network drive",
        "Relay will not start while such a drive is disconnected. It never starts with an empty profile instead.",
        storage.allow_removable,
    ));
    section.actions.push(Action::new("choose_folder", "Choose folder…", Variant::Secondary).enabled(!busy));
    if boot.active != Place::Default {
        section.actions.push(Action::new("use_default", "Use Windows default folders", Variant::Secondary).enabled(!busy));
    }
    if let Some((place, needed)) = &storage.ready {
        section.blocks.push(Block::Text {
            text: format!(
                "{} is ready. Relay will copy {} there at the next start, verify every file, then switch. The current copy is kept until you delete it.",
                place.describe(),
                location::human_size(*needed)
            ),
        });
        section.actions.push(Action::new("move", "Move at next start", Variant::Primary).enabled(!busy));
    }
}

/// `panel.input`: only "Allow a removable or network drive".
pub(super) fn input(params: &Value) -> Result<PanelView, ApiError> {
    let field = params.get("field").and_then(Value::as_str).unwrap_or_default();
    if field != "allow_removable" {
        return Err(ApiError::field("field", "This setting cannot be changed here."));
    }
    let value = params.get("value").and_then(Value::as_bool).ok_or_else(|| ApiError::field(field, "Expected on or off."))?;
    STORAGE.with(|cell| {
        let mut storage = cell.borrow_mut();
        storage.allow_removable = value;
        // A folder checked under the other rule must be checked again.
        storage.ready = None;
    });
    Ok(get())
}

/// `panel.action`: a button, with the same conditions the egui page has.
pub(super) fn action(wake: &egui::Context, params: &Value) -> Result<PanelView, ApiError> {
    let action = params.get("action").and_then(Value::as_str).unwrap_or_default();
    let defaults = location::managed().ok_or_else(|| ApiError::not_available("This window's data location is fixed."))?;
    STORAGE.with(|cell| {
        let mut storage = cell.borrow_mut();
        if storage.job.is_some() {
            return Err(ApiError::new(relay_fluxer_bridge::relay_host::ErrorCode::Busy, "Relay is still working on the last step."));
        }
        let boot = storage.boot(defaults);
        let refused = || ApiError::field("action", "This button is not part of the page right now.");
        match action {
            "reload" => storage.reload(defaults),
            "dismiss" => {
                let result = location::dismiss_result(defaults);
                storage.finish(defaults, result, "");
                storage.notice = None;
            }
            "cancel_move" if boot.as_ref().is_some_and(|b| b.pending.is_some()) => {
                let result = location::cancel(defaults);
                storage.finish(defaults, result, "The move was cancelled.");
            }
            "delete_old" if boot.as_ref().is_some_and(|b| b.pending.is_none() && b.previous.is_some()) => {
                let defaults = defaults.clone();
                storage.spawn(wake.clone(), move || Done::Deleted(location::delete_previous(&defaults)));
            }
            "move_back" => {
                let previous = boot.as_ref().filter(|b| b.pending.is_none()).and_then(|b| b.previous.clone()).ok_or_else(refused)?;
                let result = location::schedule(defaults, previous);
                storage.finish(defaults, result, "Relay will move your data back at the next start.");
            }
            "forget_old" if boot.as_ref().is_some_and(|b| b.pending.is_none() && b.previous.is_some()) => {
                let result = location::forget_previous(defaults);
                storage.finish(defaults, result, "Relay no longer tracks the old copy. Its files were not deleted.");
            }
            "choose_folder" if boot.as_ref().is_some_and(|b| b.pending.is_none() && b.previous.is_none()) => {
                // The chooser is opened by Relay, on its own thread, so the
                // page never handles a path it picked itself.
                storage.spawn(wake.clone(), || {
                    Done::Picked(
                        rfd::FileDialog::new().set_title("Choose an empty folder for your Relay data").pick_folder(),
                    )
                });
            }
            "use_default" => {
                let boot = boot.filter(|b| b.pending.is_none() && b.previous.is_none() && b.active != Place::Default).ok_or_else(refused)?;
                storage.check(wake.clone(), defaults, &boot, None);
            }
            "move" => {
                let (place, _) = storage.ready.take().ok_or_else(refused)?;
                let result = location::schedule(defaults, place);
                storage.finish(defaults, result, "Move scheduled. Quit Relay and start it again to move your data.");
            }
            _ => return Err(refused()),
        }
        Ok(())
    })?;
    Ok(get())
}

/// Background work finished: returns the new view to push, if any.
pub(super) fn tick(wake: &egui::Context) -> Option<PanelView> {
    let defaults = location::managed()?;
    let finished = STORAGE.with(|cell| {
        let mut storage = cell.borrow_mut();
        let done = match storage.job.as_ref()?.try_recv() {
            Ok(done) => done,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => {
                storage.job = None;
                return Some(());
            }
        };
        storage.job = None;
        match done {
            Done::Picked(None) => {}
            Done::Picked(Some(folder)) => {
                if let Some(boot) = storage.boot(defaults) {
                    storage.check(wake.clone(), defaults, &boot, Some(folder));
                }
            }
            Done::Checked(Ok(ready)) => storage.ready = Some(ready),
            Done::Checked(Err(error)) => storage.notice = Some((false, error)),
            Done::Deleted(result) => storage.finish(defaults, result, "The old copy was deleted."),
        }
        Some(())
    });
    finished.map(|()| get())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boot(active: Place) -> Bootstrap {
        Bootstrap { active, ..Default::default() }
    }

    fn ids(section: &Section) -> Vec<&str> {
        section.actions.iter().map(|a| a.id.as_str()).collect()
    }

    #[test]
    fn default_location_offers_choose_folder_only() {
        let storage = Storage { record: Some(Ok(boot(Place::Default))), ..Default::default() };
        let mut section = Section::default();
        fill(&storage, &mut section);
        assert_eq!(ids(&section), ["choose_folder"]);
        assert!(section.fields.iter().any(|f| f.id() == "allow_removable"));
    }

    #[test]
    fn a_failed_read_offers_try_again() {
        let storage = Storage { record: Some(Err("unreadable".into())), ..Default::default() };
        let mut section = Section::default();
        fill(&storage, &mut section);
        assert_eq!(ids(&section), ["reload"]);
    }
}
