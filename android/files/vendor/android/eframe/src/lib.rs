//! Relay uses egui only for its colours, pictures and wake-up calls; the
//! phone's window is the app's own.
pub use egui;
pub type Result<T = ()> = std::result::Result<T, ()>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
}
