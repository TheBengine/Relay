// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalCommands.ts, LexicalDequeSet.ts and LexicalUpdates.ts (triggerCommandListeners)

use super::editor::Editor;
use super::update::{self, Active};
use super::wide::Wide;
use std::any::Any;
use std::marker::PhantomData;
use std::rc::Rc;
use web_sys::{CompositionEvent, Event, InputEvent, KeyboardEvent, MouseEvent};

pub struct Command<T: 'static> {
    pub name: &'static str,
    payload: PhantomData<fn(T)>,
}
impl<T> Clone for Command<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Command<T> {}
impl<T> Command<T> {
    pub const fn new(name: &'static str) -> Self {
        Self { name, payload: PhantomData }
    }
}

/// What is written in place of the selection: a text, or an event that carries one.
#[derive(Clone)]
pub enum Insertion {
    Text(Wide),
    Event(InputEvent),
}

macro_rules! commands {
    ($($(#[$doc:meta])* $name:ident: $payload:ty;)*) => {$(
        $(#[$doc])*
        pub const $name: Command<$payload> = Command::new(stringify!($name));
    )*};
}
commands! {
    SELECTION_CHANGE: ();
    CLICK: MouseEvent;
    BEFORE_INPUT: InputEvent;
    INPUT: InputEvent;
    COMPOSITION_START: CompositionEvent;
    COMPOSITION_END: CompositionEvent;
    /// True deletes backwards.
    DELETE_CHARACTER: bool;
    /// True leaves the caret before the break.
    INSERT_LINE_BREAK: bool;
    INSERT_PARAGRAPH: ();
    CONTROLLED_TEXT_INSERTION: Insertion;
    /// A clipboard, input or keyboard event.
    PASTE: Event;
    REMOVE_TEXT: Option<InputEvent>;
    DELETE_WORD: bool;
    DELETE_LINE: bool;
    FORMAT_TEXT: u32;
    UNDO: ();
    REDO: ();
    KEY_DOWN: KeyboardEvent;
    KEY_ARROW_RIGHT: KeyboardEvent;
    KEY_ARROW_LEFT: KeyboardEvent;
    KEY_ARROW_UP: KeyboardEvent;
    KEY_ARROW_DOWN: KeyboardEvent;
    MOVE_TO_START: KeyboardEvent;
    MOVE_TO_END: KeyboardEvent;
    KEY_ENTER: Option<KeyboardEvent>;
    KEY_SPACE: KeyboardEvent;
    KEY_BACKSPACE: KeyboardEvent;
    KEY_ESCAPE: KeyboardEvent;
    KEY_DELETE: KeyboardEvent;
    KEY_TAB: KeyboardEvent;
    KEY_MODIFIER: KeyboardEvent;
    DROP: Event;
    DRAGSTART: Event;
    DRAGOVER: Event;
    DRAGEND: Event;
    COPY: Option<Event>;
    CUT: Option<Event>;
    SELECT_ALL: KeyboardEvent;
    CLEAR_EDITOR: ();
    CLEAR_HISTORY: ();
    CAN_REDO: bool;
    CAN_UNDO: bool;
    FOCUS: Event;
    BLUR: Event;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Priority {
    Editor,
    Low,
    Normal,
    High,
    Critical,
    /// Ahead of everything registered as `Critical`.
    BeforeCritical,
}

type Listener = Rc<dyn Fn(&dyn Any) -> bool>;

/// The listeners of one command, by priority, each list in the order they are asked.
#[derive(Default)]
pub(super) struct Listeners([Vec<(u32, Listener)>; 5]);

pub type Off = Box<dyn FnOnce()>;

pub fn off_all(all: impl IntoIterator<Item = Off>) -> Off {
    let all: Vec<Off> = all.into_iter().collect();
    Box::new(move || all.into_iter().rev().for_each(|off| off()))
}

impl Editor {
    pub fn on_command<T: 'static>(
        &self,
        command: Command<T>,
        priority: Priority,
        listener: impl Fn(&T) -> bool + 'static,
    ) -> Off {
        let id = self.next_id();
        let listener: Listener = Rc::new(move |payload| payload.downcast_ref().is_some_and(&listener));
        {
            let mut commands = self.0.commands.borrow_mut();
            let lists = &mut commands.entry(command.name).or_default().0;
            match priority {
                Priority::BeforeCritical => lists[4].insert(0, (id, listener)),
                priority => lists[priority as usize].push((id, listener)),
            }
        }
        let editor = self.downgrade();
        Box::new(move || {
            if let Some(editor) = editor.upgrade() {
                if let Some(lists) = editor.0.commands.borrow_mut().get_mut(command.name) {
                    lists.0.iter_mut().for_each(|list| list.retain(|(other, _)| *other != id));
                }
            }
        })
    }

    pub fn dispatch<T: 'static>(&self, command: Command<T>, payload: T) -> bool {
        self.dispatch_any(command.name, &payload)
    }

    fn dispatch_any(&self, name: &'static str, payload: &dyn Any) -> bool {
        if name == SELECTION_CHANGE.name {
            if !update::is_writing(self) {
                let mut handled = false;
                self.update_sync(|| handled = self.dispatch_any(name, payload));
                return handled;
            }
            *self.0.last_notified.borrow_mut() = Active::state().selection().map(|selection| selection.copy());
        }
        for priority in (0..5).rev() {
            let listeners: Vec<Listener> = match self.0.commands.borrow().get(name) {
                Some(lists) => lists.0[priority].iter().map(|(_, listener)| listener.clone()).collect(),
                None => return false,
            };
            if listeners.is_empty() {
                continue;
            }
            let mut handled = false;
            self.update_sync(|| handled = listeners.iter().any(|listener| listener(payload)));
            if handled {
                return true;
            }
        }
        false
    }
}
