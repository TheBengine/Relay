//! Notifications of the desktop, shown by the window program. The Linux side
//! of `notifications.rs`: it keeps who a notification was for, so a click on
//! an old one of another sign-in opens nothing.
use crate::notifications::{Notification, NotificationClick};
use std::sync::Mutex;

type Clicked = std::sync::Arc<dyn Fn(NotificationClick) + Send + Sync>;

struct Shown {
    next: u64,
    waiting: Vec<(u64, NotificationClick, Clicked)>,
}

static SHOWN: Mutex<Shown> = Mutex::new(Shown { next: 1, waiting: Vec::new() });

/// The most that can still be clicked, as in the window program.
const KEPT: usize = 40;

fn plain(text: &str, longest: usize) -> String {
    text.chars().filter(|c| !c.is_control() || *c == '\n').take(longest).collect()
}

/// Some desktops read the text as HTML.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub(crate) fn show(notification: Notification, clicked: Clicked) -> Result<(), String> {
    let mut shown = SHOWN.lock().unwrap_or_else(|held| held.into_inner());
    let id = shown.next;
    let told = crate::linux::shell::tell(&serde_json::json!({
        "op": "notify", "id": id,
        "title": plain(&notification.title, 63),
        "body": escaped(&plain(&notification.body, 255)),
    }));
    if !told {
        return Err("Relay's window is not open.".into());
    }
    shown.next += 1;
    if shown.waiting.len() >= KEPT {
        shown.waiting.remove(0);
    }
    let Notification { origin, target, guard, .. } = notification;
    shown.waiting.push((id, NotificationClick { origin, target, guard }, clicked));
    Ok(())
}

/// The person clicked the notification with this number.
pub(crate) fn clicked(id: u64) {
    let found = {
        let mut shown = SHOWN.lock().unwrap_or_else(|held| held.into_inner());
        let at = shown.waiting.iter().position(|(shown, ..)| *shown == id);
        at.map(|at| shown.waiting.remove(at))
    };
    if let Some((_, click, run)) = found {
        run(click);
    }
}
