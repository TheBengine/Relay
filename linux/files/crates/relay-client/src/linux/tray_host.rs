//! Is there a place for icons in the panel? KDE, Cinnamon, Xfce and Ubuntu's
//! GNOME have one, a plain GNOME has not. Without one, a hidden window could
//! not be found again.
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

static PRESENT: AtomicBool = AtomicBool::new(false);

pub(crate) fn present() -> bool {
    PRESENT.load(Ordering::Relaxed)
}

fn ask(connection: &zbus::blocking::Connection) -> bool {
    zbus::blocking::Proxy::new(
        connection,
        "org.kde.StatusNotifierWatcher",
        "/StatusNotifierWatcher",
        "org.kde.StatusNotifierWatcher",
    )
    .and_then(|watcher| watcher.get_property::<bool>("IsStatusNotifierHostRegistered"))
    .unwrap_or(false)
}

/// Looks now, and then now and again: the panel can come after Relay, and it
/// can be restarted. `changed` runs when the answer changes.
pub(crate) fn watch(changed: impl Fn() + Send + 'static) {
    let _ = std::thread::Builder::new().name("relay-tray-host".into()).spawn(move || {
        let mut connection = None;
        let started = std::time::Instant::now();
        loop {
            if connection.is_none() {
                connection = zbus::blocking::Connection::session().ok();
            }
            let now = connection.as_ref().is_some_and(ask);
            if PRESENT.swap(now, Ordering::Relaxed) != now {
                changed();
            }
            std::thread::sleep(Duration::from_secs(if started.elapsed() < Duration::from_secs(30) { 1 } else { 10 }));
        }
    });
}
