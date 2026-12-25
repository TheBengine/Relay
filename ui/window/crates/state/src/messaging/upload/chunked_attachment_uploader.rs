// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/upload/ChunkedAttachmentUploader.ts

use super::local_file::LocalFile;
use crate::messaging::retry_after_utils::resolve_retry_after_ms;
use crate::messaging::send_error::SendError;
use crate::messaging::tasks::all;
use base::Str;
use host::log::Logger;
use host::timers::{sleep, Backoff, Timer};
use host::http::{self, Abort};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const LOGGER: Logger = Logger::new("ChunkedAttachmentUploader");
const MAX_CONCURRENT_PARTS: usize = 4;
const PART_MAX_ATTEMPTS: u32 = 8;
const PART_RETRY_MIN_DELAY_MS: f64 = 500.0;
const PART_RETRY_MAX_DELAY_MS: f64 = 8000.0;
const PART_RETRY_HARD_CAP_MS: f64 = 30_000.0;
const PART_STALL_TIMEOUT_MS: f64 = 30_000.0;
/// Relay has the bytes at once; its answer comes when they are on the server, which takes long on a slow connection.
/// Relay itself ends an upload that stands still.
const PART_RESPONSE_TIMEOUT_MS: f64 = 6.0 * 3_600_000.0;
const ONLINE_LOOK_MS: f64 = 250.0;

#[derive(Clone, Debug, PartialEq)]
pub struct ChunkedUploadPart {
    pub part_number: u32,
    pub upload_url: Str,
}

pub struct ChunkedUploadPlan {
    pub file: LocalFile,
    pub content_type: Str,
    pub part_size: f64,
    pub parts: Vec<ChunkedUploadPart>,
}

fn is_transient_error(error: &SendError) -> bool {
    *error == SendError::PartStalled
        || error.no_answer()
        || error.http().is_some_and(|error| matches!(error.status, 408 | 425 | 429 | 500..))
}

struct Progress<F> {
    loaded: RefCell<Vec<f64>>,
    total: f64,
    tell: F,
}

impl<F: Fn(f64)> Progress<F> {
    fn loaded(&self, part: usize) -> f64 {
        self.loaded.borrow().get(part).copied().unwrap_or_default()
    }
    fn set(&self, part: usize, bytes: f64) {
        if let Some(loaded) = self.loaded.borrow_mut().get_mut(part) {
            *loaded = bytes;
        }
        let sum: f64 = self.loaded.borrow().iter().sum();
        (self.tell)(sum.min(self.total));
    }
}

/// `on_progress` is told the bytes that have been sent.
pub async fn upload_file_in_chunks(plan: ChunkedUploadPlan, signal: &Abort, on_progress: impl Fn(f64) + 'static) -> Result<(), SendError> {
    let progress = Rc::new(Progress { loaded: RefCell::new(vec![0.0; plan.parts.len()]), total: plan.file.size, tell: on_progress });
    let next = Cell::new(0);
    // Dropping the others ends their requests when one fails.
    let worker = || async {
        while let Some(part) = plan.parts.get(next.get()) {
            let index = next.replace(next.get() + 1);
            upload_part(&plan, part, index, signal, &progress).await?;
        }
        Ok(())
    };
    let work = all((0..MAX_CONCURRENT_PARTS.min(plan.parts.len())).map(|_| worker()));
    signal.race(work).await.unwrap_or(Err(SendError::Aborted)).map(drop)
}

async fn upload_part(
    plan: &ChunkedUploadPlan,
    part: &ChunkedUploadPart,
    index: usize,
    signal: &Abort,
    progress: &Rc<Progress<impl Fn(f64) + 'static>>,
) -> Result<(), SendError> {
    let start = index as f64 * plan.part_size;
    let end = (start + plan.part_size).min(plan.file.size);
    let size = (end - start).max(0.0);
    let backoff = Backoff::new(PART_RETRY_MIN_DELAY_MS, PART_RETRY_MAX_DELAY_MS);
    let mut attempt = 0;
    loop {
        attempt += 1;
        let abort = signal.child();
        let stalled = Rc::new(Cell::new(false));
        let stall_timer = Rc::new(RefCell::new(None));
        let arm = {
            let (abort, stalled, timer) = (abort.clone(), stalled.clone(), stall_timer.clone());
            move |ms: f64| {
                let (abort, stalled) = (abort.clone(), stalled.clone());
                let new = Timer::after(ms, move || {
                    stalled.set(true);
                    abort.abort();
                });
                let old = timer.borrow_mut().replace(new);
                drop(old);
            }
        };
        arm(PART_STALL_TIMEOUT_MS);
        let mut request = http::put(&*part.upload_url).without_auth().header("Content-Type", &*plan.content_type).abort(&abort);
        if let Some(chunk) = plan.file.slice(start, end) {
            request = request.blob(chunk);
        }
        let told = progress.clone();
        let request = request.on_progress(move |loaded, _| {
            let loaded = loaded.min(size);
            arm(if loaded < size { PART_STALL_TIMEOUT_MS } else { PART_RESPONSE_TIMEOUT_MS });
            if loaded > told.loaded(index) {
                told.set(index, loaded);
            }
        });
        let result = request.done().await;
        let timer = stall_timer.borrow_mut().take();
        drop(timer);
        let error = match result {
            Ok(()) => {
                progress.set(index, size);
                return Ok(());
            }
            Err(_) if stalled.get() && !signal.is_aborted() => SendError::PartStalled,
            Err(error) => SendError::Http(error),
        };
        if error.is_abort_error() {
            return Err(error);
        }
        let number = part.part_number;
        if attempt >= PART_MAX_ATTEMPTS || !is_transient_error(&error) {
            LOGGER.warn(format!("Part {number} failed after {attempt} attempts; giving up: {error}"));
            return Err(error);
        }
        let hint = error.http().and_then(resolve_retry_after_ms).map(|ms| ms.min(PART_RETRY_HARD_CAP_MS));
        let delay = backoff.next().max(hint.unwrap_or_default());
        LOGGER.debug(format!("Part {number} attempt {attempt} failed, retrying in {}ms: {error}", delay.round()));
        progress.set(index, 0.0);
        sleep(delay).await;
        while !host::http::is_online() {
            sleep(ONLINE_LOOK_MS).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messaging::tasks::{settle, spawn};
    use host::http::Reply;
    use serde_json::json;

    fn upload(parts: u32, answer: impl Fn(&str, usize) -> u16 + 'static) -> (Option<Result<(), SendError>>, Vec<String>, f64) {
        let asked = Rc::new(RefCell::new(Vec::new()));
        let log = asked.clone();
        http::answer_with(move |out| {
            log.borrow_mut().push(out.url.rsplit('/').next().unwrap().to_string());
            let count = log.borrow().iter().filter(|url| out.url.ends_with(*url)).count();
            Reply::of(answer(&out.url, count), json!({}))
        });
        let (result, sent) = (Rc::new(RefCell::new(None)), Rc::new(Cell::new(0.0)));
        let (out, told) = (result.clone(), sent.clone());
        spawn(async move {
            let plan = ChunkedUploadPlan {
                file: LocalFile { size: 25.0, ..Default::default() },
                content_type: "a/b".into(),
                part_size: 10.0,
                parts: (1..=parts).map(|number| ChunkedUploadPart { part_number: number, upload_url: format!("https://s.example/{number}").into() }).collect(),
            };
            *out.borrow_mut() = Some(upload_file_in_chunks(plan, &Abort::new(), move |bytes| told.set(bytes)).await);
        });
        settle();
        let asked = asked.borrow().clone();
        (result.take(), asked, sent.get())
    }

    #[test]
    fn a_part_is_tried_again_after_a_passing_fault_only() {
        let (result, asked, sent) = upload(3, |url, count| if url.ends_with('2') && count < 3 { 503 } else { 200 });
        assert_eq!((result, asked.iter().filter(|url| *url == "2").count(), asked.len(), sent), (Some(Ok(())), 3, 5, 25.0));
        let (result, asked, _) = upload(1, |_, _| 403);
        assert_eq!((result.unwrap().unwrap_err().http().map(|error| error.status), asked.len()), (Some(403), 1));
        assert_eq!(upload(1, |_, _| 500).1.len(), PART_MAX_ATTEMPTS as usize);
    }
}
