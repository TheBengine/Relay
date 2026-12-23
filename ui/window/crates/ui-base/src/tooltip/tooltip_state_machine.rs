// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/tooltip/TooltipStateMachine.ts

/// What must be so for any tooltip to be there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Environment {
    pub disabled: bool,
    pub context_menu_open: bool,
    pub keyboard_mode: bool,
    pub hover_controls: bool,
    pub has_content: bool,
}
impl Environment {
    fn allows(&self) -> bool {
        !self.disabled && !self.context_menu_open && self.hover_controls && self.has_content
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Event {
    Environment(Environment),
    Hover { hovered: bool, delay: bool },
    Focus { focused: bool, delay: bool },
    DelayElapsed,
    Dismiss,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Shown {
    Hidden,
    Delayed,
    Visible,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Snapshot {
    pub environment: Environment,
    pub hovered: bool,
    pub focused: bool,
    pub delay_pending: bool,
    pub dismissed: bool,
}

impl Snapshot {
    pub fn new(environment: Environment) -> Self {
        Self { environment, hovered: false, focused: false, delay_pending: false, dismissed: false }
    }

    /// The pointer is on it, or the focus in keyboard mode.
    pub fn has_driver(&self) -> bool {
        self.hovered || (self.environment.keyboard_mode && self.focused)
    }

    pub fn shown(&self) -> Shown {
        match self.environment.allows() && self.has_driver() && !self.dismissed {
            false => Shown::Hidden,
            true if self.delay_pending => Shown::Delayed,
            true => Shown::Visible,
        }
    }

    pub fn after(self, event: Event) -> Self {
        let allows = self.environment.allows();
        match event {
            Event::Environment(environment) => {
                let suppressed =
                    !environment.allows() || (self.focused && !self.hovered && !environment.keyboard_mode);
                Self {
                    environment,
                    delay_pending: self.delay_pending && !suppressed,
                    dismissed: self.dismissed || suppressed,
                    ..self
                }
            }
            Event::Hover { hovered, delay } => Self {
                hovered,
                delay_pending: if hovered {
                    delay
                } else {
                    self.focused && self.environment.keyboard_mode && self.delay_pending
                },
                dismissed: if hovered { !allows && self.dismissed } else { self.focused && self.dismissed },
                ..self
            },
            Event::Focus { focused, delay } => Self {
                focused,
                delay_pending: if focused && self.environment.keyboard_mode {
                    delay
                } else {
                    self.hovered && self.delay_pending
                },
                dismissed: match () {
                    () if self.hovered => self.dismissed,
                    () if !focused => false,
                    () if !allows => self.dismissed,
                    () => !self.environment.keyboard_mode,
                },
                ..self
            },
            Event::DelayElapsed => Self { delay_pending: false, ..self },
            Event::Dismiss => Self { delay_pending: false, dismissed: true, ..self },
        }
    }
}
