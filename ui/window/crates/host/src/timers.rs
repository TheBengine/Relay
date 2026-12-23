// STUB until the real one lands from the connection thread.
use std::cell::RefCell;
use std::rc::Rc;
pub use view::Timer;

pub async fn sleep(_ms: i32) {}

/// Runs the last call, once nothing came for `ms`.
#[derive(Clone)]
pub struct Debounce {
    ms: i32,
    timer: Rc<RefCell<Option<Timer>>>,
}
impl Debounce {
    pub fn new(ms: i32) -> Self {
        Self { ms, timer: Rc::default() }
    }
    pub fn call(&self, run: impl FnOnce() + 'static) {
        *self.timer.borrow_mut() = Some(Timer::after(self.ms, run));
    }
    pub fn cancel(&self) {
        self.timer.borrow_mut().take();
    }
}
