//! Notifications of the phone, shown by the app. It keeps who each one was
//! for, so a tap on an old one of another sign-in opens nothing.
use crate::notifications::{Notification, NotificationClick};
use std::sync::{Arc, Mutex};

type Clicked = Arc<dyn Fn(NotificationClick) + Send + Sync>;

struct Shown {
    next: u64,
    waiting: Vec<(u64, NotificationClick, Clicked)>,
}

static SHOWN: Mutex<Shown> = Mutex::new(Shown { next: 1, waiting: Vec::new() });

/// The most that can still be tapped.
const KEPT: usize = 40;

pub(super) fn plain(text: &str, longest: usize) -> String {
    text.chars().filter(|c| !c.is_control() || *c == '\n').take(longest).collect()
}

pub(crate) fn show(notification: Notification, clicked: Clicked) -> Result<(), String> {
    let id = {
        let mut shown = SHOWN.lock().unwrap_or_else(|held| held.into_inner());
        let id = shown.next;
        shown.next += 1;
        if shown.waiting.len() >= KEPT {
            shown.waiting.remove(0);
        }
        let click = NotificationClick {
            origin: notification.origin.clone(),
            target: notification.target.clone(),
            guard: notification.guard.clone(),
        };
        shown.waiting.push((id, click, clicked));
        id
    };
    let told = super::tell("notify", serde_json::json!({
        "id": id,
        // Messages of one conversation belong together.
        "group": format!("{}|{:?}", notification.origin.url, notification.target),
        "title": plain(&notification.title, 80),
        "body": plain(&notification.body, 400),
    }));
    if !told {
        take(id);
        return Err("Turn on notifications for Relay in the phone's settings.".into());
    }
    Ok(())
}

fn take(id: u64) -> Option<(u64, NotificationClick, Clicked)> {
    let mut shown = SHOWN.lock().unwrap_or_else(|held| held.into_inner());
    let at = shown.waiting.iter().position(|(shown, ..)| *shown == id)?;
    Some(shown.waiting.remove(at))
}

/// The person tapped the notification with this number.
pub(super) fn clicked(id: u64) {
    if let Some((_, click, run)) = take(id) {
        run(click);
    }
}
