// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/state/HoldSources.ts

use crate::keybindings::runtime_keybinds::HoldAction;
use base::Str;
use host::timers::Timer;
use std::cell::RefCell;
use std::collections::HashSet;

/// Which keys, mouse buttons and gamepads hold a hold-to-talk or hold-to-mute shortcut down.
#[derive(Default)]
pub struct HoldSources {
    ptt: RefCell<HashSet<Str>>,
    priority: RefCell<HashSet<Str>>,
    ptm: RefCell<HashSet<Str>>,
    priority_vad: RefCell<HashSet<Str>>,
    release_timer: RefCell<Option<Timer>>,
}

fn add(sources: &RefCell<HashSet<Str>>, source: &Str) -> bool {
    let mut sources = sources.borrow_mut();
    sources.insert(source.clone()) && sources.len() == 1
}

fn remove(sources: &RefCell<HashSet<Str>>, source: &Str) -> bool {
    let mut sources = sources.borrow_mut();
    sources.remove(source) && sources.is_empty()
}

impl HoldSources {
    pub fn priority_speaker_held(&self) -> bool {
        !self.priority.borrow().is_empty() || !self.priority_vad.borrow().is_empty()
    }

    /// Whether it is the first.
    pub fn press(&self, action: HoldAction, source: &Str) -> bool {
        match action {
            HoldAction::PushToTalk | HoldAction::PushToTalkPriority => {
                if self.ptt.borrow().contains(source) {
                    return false;
                }
                if action == HoldAction::PushToTalkPriority {
                    self.priority.borrow_mut().insert(source.clone());
                }
                self.clear_release_timer();
                add(&self.ptt, source)
            }
            HoldAction::PushToMute => add(&self.ptm, source),
            HoldAction::PriorityVad => add(&self.priority_vad, source),
        }
    }

    /// `released` runs when nothing holds it any more; for talking only after `delay` milliseconds.
    pub fn release(&self, action: HoldAction, source: &Str, delay: f64, released: impl FnOnce() + 'static) {
        match action {
            HoldAction::PushToTalk | HoldAction::PushToTalkPriority => {
                if !self.ptt.borrow_mut().remove(source) {
                    return;
                }
                self.priority.borrow_mut().remove(source);
                if !self.ptt.borrow().is_empty() {
                    return;
                }
                *self.release_timer.borrow_mut() = Some(Timer::after(delay, released));
            }
            HoldAction::PushToMute => {
                if remove(&self.ptm, source) {
                    released();
                }
            }
            HoldAction::PriorityVad => {
                if remove(&self.priority_vad, source) {
                    released();
                }
            }
        }
    }

    pub fn reset_push_to_talk(&self) {
        self.ptt.borrow_mut().clear();
        self.priority.borrow_mut().clear();
        self.clear_release_timer();
    }

    pub fn reset_push_to_mute(&self) {
        self.ptm.borrow_mut().clear();
        self.priority_vad.borrow_mut().clear();
    }

    fn clear_release_timer(&self) {
        drop(self.release_timer.borrow_mut().take());
    }
}
