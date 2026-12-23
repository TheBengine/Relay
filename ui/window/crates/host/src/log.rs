// STUB until the real one lands from the connection thread.
#[derive(Clone, Copy)]
pub struct Logger(&'static str);
impl Logger {
    pub const fn new(name: &'static str) -> Self {
        Self(name)
    }
    fn say(&self, _what: impl std::fmt::Display) {
        let _ = self.0;
    }
    pub fn debug(&self, what: impl std::fmt::Display) {
        self.say(what);
    }
    pub fn info(&self, what: impl std::fmt::Display) {
        self.say(what);
    }
    pub fn warn(&self, what: impl std::fmt::Display) {
        self.say(what);
    }
    pub fn error(&self, what: impl std::fmt::Display) {
        self.say(what);
    }
}
