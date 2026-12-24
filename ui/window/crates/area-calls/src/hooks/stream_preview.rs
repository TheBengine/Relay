// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/useStreamPreview.ts and utils/StreamPreviewPermissionUtils.ts

use base::constants::stream_constants::{
    STREAM_PREVIEW_INITIAL_UPLOAD_INTERVAL_MS, STREAM_PREVIEW_INITIAL_UPLOAD_MAX_ATTEMPTS, STREAM_PREVIEW_REFRESH_INTERVAL_MS,
};
use base::{Id, Permissions, Str};
use host::log::Logger;
use host::timers::{now, Timer};
use host::http;
use rx::ObsMap;
use std::cell::RefCell;
use std::collections::BTreeMap;
use ::state::app::endpoints;
use ::state::permission;
use ::state::permissions::permission::On;
use view::prelude::*;

const LOGGER: Logger = Logger::new("useStreamPreview");
const PREVIEW_CACHE_MAX: usize = 24;
const REFRESH_MS: f64 = STREAM_PREVIEW_REFRESH_INTERVAL_MS as f64;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct StreamPreview {
    pub url: Option<Str>,
    pub is_loading: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Status {
    #[default]
    Idle,
    Loading,
    Ready,
    Missing,
    Error,
}

#[derive(Default)]
struct Record {
    status: Status,
    url: Option<Str>,
    fetched_at: f64,
    missing_attempts: u32,
    next_fetch_at: f64,
    last_used_at: f64,
    is_fetching: bool,
    timer: Option<Timer>,
    subscribers: usize,
}
impl Record {
    fn is_fresh(&self) -> bool {
        self.url.is_some() && now() - self.fetched_at < REFRESH_MS
    }
    fn shown(&self) -> StreamPreview {
        let is_first_tries = self.status == Status::Missing
            && self.url.is_none()
            && self.missing_attempts < STREAM_PREVIEW_INITIAL_UPLOAD_MAX_ATTEMPTS;
        StreamPreview { url: self.url.clone(), is_loading: self.status == Status::Loading || is_first_tries }
    }
    /// How long until the picture is asked for again.
    fn wait(&self) -> f64 {
        let at = if self.status == Status::Ready && self.fetched_at > 0.0 { self.fetched_at + REFRESH_MS } else { self.next_fetch_at };
        (at - now()).max(0.0)
    }
    fn mark_missing(&mut self) {
        self.status = Status::Missing;
        self.fetched_at = now();
        self.last_used_at = self.fetched_at;
        self.missing_attempts += 1;
        let is_quick = self.missing_attempts < STREAM_PREVIEW_INITIAL_UPLOAD_MAX_ATTEMPTS;
        let wait = if is_quick { STREAM_PREVIEW_INITIAL_UPLOAD_INTERVAL_MS } else { STREAM_PREVIEW_REFRESH_INTERVAL_MS };
        self.next_fetch_at = self.fetched_at + f64::from(wait);
    }
    fn mark_ready(&mut self, url: Str) {
        self.url = Some(url);
        self.status = Status::Ready;
        self.fetched_at = now();
        self.last_used_at = self.fetched_at;
        self.next_fetch_at = self.fetched_at + REFRESH_MS;
        self.missing_attempts = 0;
    }
}

fn revoke(url: Option<Str>) {
    if let Some(url) = url {
        let _ = web_sys::Url::revoke_object_url(&url);
    }
}

/// The small pictures of shared screens, by stream.
#[derive(Default)]
struct StreamPreviews {
    records: RefCell<BTreeMap<Str, Record>>,
    shown: ObsMap<Str, StreamPreview>,
}

rx::store!(fn stream_previews() -> StreamPreviews = StreamPreviews::default(););

impl StreamPreviews {
    fn with<R>(&self, key: &Str, change: impl FnOnce(&mut Record) -> R) -> R {
        let mut records = self.records.borrow_mut();
        change(records.entry(key.clone()).or_default())
    }
    fn tell(&self, key: &Str) {
        let shown = self.with(key, |record| record.shown());
        if rx::untracked(|| self.shown.get(key)).as_ref() != Some(&shown) {
            self.shown.insert(key.clone(), shown);
        }
    }
    fn schedule(&'static self, key: &Str) {
        let of = key.clone();
        self.with(key, |record| {
            if record.subscribers > 0 && record.timer.is_none() {
                let wait = record.wait() as i32;
                record.timer = Some(Timer::after(wait, move || self.fetch(&of)));
            }
        });
    }
    fn fetch(&'static self, key: &Str) {
        let begins = self.with(key, |record| {
            record.timer = None;
            if record.is_fetching {
                return None;
            }
            record.status = if record.is_fresh() { Status::Ready } else { Status::Loading };
            record.is_fetching = record.status == Status::Loading;
            Some(record.is_fetching)
        });
        let Some(begins) = begins else { return };
        self.tell(key);
        if !begins {
            return self.schedule(key);
        }
        let key = key.clone();
        view::spawn(async move {
            let blob = http::get(endpoints::stream_preview(&key)).blob_reply().await;
            let old = match blob {
                Ok(blob) => match web_sys::Url::create_object_url_with_blob(&blob) {
                    Ok(url) => self.with(&key, |record| {
                        let old = record.url.take();
                        record.mark_ready(url.into());
                        old
                    }),
                    Err(_) => None,
                },
                Err(error) if error.status == 404 => self.with(&key, |record| {
                    record.mark_missing();
                    record.url.take()
                }),
                Err(error) => {
                    LOGGER.error(format!("preview fetch failed: {}", error.text()));
                    self.with(&key, |record| {
                        record.status = Status::Error;
                        record.fetched_at = now();
                        record.last_used_at = record.fetched_at;
                        record.next_fetch_at = record.fetched_at + REFRESH_MS;
                    });
                    None
                }
            };
            self.with(&key, |record| record.is_fetching = false);
            self.tell(&key);
            revoke(old);
            self.schedule(&key);
            self.prune();
        });
    }
    /// Forgets what nobody looks at: without a picture at once, with one when there are too many.
    fn prune(&self) {
        let mut gone = Vec::new();
        {
            let mut records = self.records.borrow_mut();
            let mut kept: Vec<(f64, Str)> = Vec::new();
            for (key, record) in records.iter() {
                if record.url.is_some() {
                    kept.push((record.last_used_at, key.clone()));
                } else if record.subscribers == 0 && !record.is_fetching {
                    gone.push(key.clone());
                }
            }
            kept.sort_by(|a, b| a.0.total_cmp(&b.0));
            let too_many = kept.len().saturating_sub(PREVIEW_CACHE_MAX);
            let unused = kept.into_iter().filter(|(_, key)| records.get(key).is_some_and(|record| record.subscribers == 0));
            gone.extend(unused.take(too_many).map(|(_, key)| key));
            for key in &gone {
                revoke(records.remove(key).and_then(|record| record.url));
            }
        }
        for key in gone {
            self.shown.remove(&key);
        }
    }
    fn subscribe(&'static self, key: &Str) {
        self.with(key, |record| {
            record.subscribers += 1;
            record.last_used_at = now();
            if record.is_fetching {
                record.status = Status::Loading;
            } else if record.is_fresh() {
                record.status = Status::Ready;
            }
        });
        self.tell(key);
        if !self.with(key, |record| record.is_fetching) {
            self.schedule(key);
        }
    }
    fn unsubscribe(&self, key: &Str) {
        self.with(key, |record| {
            record.subscribers = record.subscribers.saturating_sub(1);
            if record.subscribers == 0 {
                record.timer = None;
            }
        });
        self.prune();
    }
}

/// `canViewStreamPreview`
pub fn can_view_stream_preview(guild: Option<Id>, channel: Option<Id>) -> bool {
    guild.is_none() || channel.is_none() || permission().can(Permissions::CONNECT, On::either(channel, guild))
}

/// The last small picture of a shared screen, asked for as long as somebody looks at it.
pub fn use_stream_preview(enabled: bool, stream_key: &Str) -> StreamPreview {
    let key = Some(stream_key.clone()).filter(|key| enabled && !key.is_empty());
    use_effect(key.clone(), with!((key) move || {
        let key = key?;
        stream_previews().subscribe(&key);
        Some(move || stream_previews().unsubscribe(&key))
    }));
    key.and_then(|key| stream_previews().shown.get(&key)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_picture_is_asked_for_quickly_at_first() {
        let mut record = Record::default();
        for _ in 1..STREAM_PREVIEW_INITIAL_UPLOAD_MAX_ATTEMPTS {
            record.mark_missing();
            assert!(record.shown().is_loading && record.wait() <= 1000.0);
        }
        record.mark_missing();
        assert!(!record.shown().is_loading && record.wait() > 1000.0);
        record.mark_ready("blob:x".into());
        assert!(record.is_fresh() && record.missing_attempts == 0 && record.wait() > 1000.0);
    }
}
