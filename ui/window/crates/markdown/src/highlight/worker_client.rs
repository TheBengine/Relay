// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/code_highlighting/utils/ArboriumHighlightWorkerClient.ts

//! The queue before the worker that colours code: one text at a time, never
//! too many waiting, and nothing that hangs forever.

use base::constants::limit_constants::{MAX_CODE_HIGHLIGHT_OUTPUT_LENGTH, MAX_CODE_HIGHLIGHT_SOURCE_LENGTH};
use base::text::utf16_len;
use base::time::now;
use std::cell::RefCell;
use std::collections::VecDeque;
use view::js_sys::{Object, Reflect};
use view::prelude::*;

const WORKER: &str = "highlight/worker.js";
const MAX_RETAINED_JOBS: usize = 8;
const MAX_RETAINED_SOURCE_LENGTH: usize = 128 * 1024;
const MAX_QUEUE_AGE: i32 = 12_000;
const INITIALIZATION_TIMEOUT: i32 = 10_000;
const HIGHLIGHT_TIMEOUT: i32 = 2_000;
const IDLE_TIMEOUT: i32 = 30_000;

/// Called once with the HTML, or `None` when the text stays without colours.
type Done = Box<dyn FnOnce(Option<Str>)>;

struct Job {
    id: u32,
    language: &'static str,
    source: Str,
    length: usize,
    enqueued_at: f64,
    done: Done,
    /// First how long it may wait, then how long the worker may take.
    timeout: Option<Timer>,
}

struct Running {
    worker: web::Worker,
    _listeners: [Listener; 3],
}

#[derive(Default)]
struct Client {
    running: Option<Running>,
    active: Option<Job>,
    pending: VecDeque<Job>,
    last_id: u32,
    idle: Option<Timer>,
}

thread_local! {
    static CLIENT: RefCell<Client> = RefCell::default();
}
fn client<R>(f: impl FnOnce(&mut Client) -> R) -> R {
    CLIENT.with(|client| f(&mut client.borrow_mut()))
}

/// Stops the job when dropped before it is done.
#[must_use = "the job is cancelled when this is dropped"]
pub struct JobGuard(u32);
impl Drop for JobGuard {
    fn drop(&mut self) {
        cancel(self.0);
    }
}

impl Client {
    fn terminate(&mut self) {
        self.idle = None;
        if let Some(running) = self.running.take() {
            running.worker.terminate();
        }
    }

    fn take_pending(&mut self, id: u32) -> Option<Job> {
        let at = self.pending.iter().position(|job| job.id == id)?;
        self.pending.remove(at)
    }

    fn worker(&mut self) -> Result<web::Worker, JsValue> {
        if self.running.is_none() {
            let options = web::WorkerOptions::new();
            options.set_type(web::WorkerType::Module);
            options.set_name("arborium-highlight-worker");
            let worker = web::Worker::new_with_options(&view::dom::own_file(WORKER), &options)?;
            let listeners = [
                Listener::new(&worker, "message", |e: web::MessageEvent| on_message(&e.data())),
                Listener::new(&worker, "error", |e: web::Event| {
                    e.prevent_default();
                    let message = Reflect::get(&e, &"message".into()).unwrap_or_default();
                    fail(&format!("crashed: {}", message.as_string().unwrap_or_default()));
                }),
                Listener::new(&worker, "messageerror", |_: web::Event| fail("message could not be decoded")),
            ];
            self.running = Some(Running { worker: worker.clone(), _listeners: listeners });
            return Ok(worker);
        }
        self.running.as_ref().map(|running| running.worker.clone()).ok_or(JsValue::NULL)
    }

    fn arm(&mut self, ms: i32) {
        if let Some(job) = &mut self.active {
            job.timeout = Some(Timer::after(ms, move || fail(&format!("timed out after {ms}ms"))));
        }
    }
}

/// The worker is broken: nobody waiting gets colours, the next text starts a new one.
fn fail(message: &str) {
    web::console::warn_1(&format!("Arborium highlight worker {message}").into());
    let given_up = client(|client| {
        client.terminate();
        client.active.take().into_iter().chain(client.pending.drain(..)).collect::<Vec<_>>()
    });
    given_up.into_iter().for_each(|job| (job.done)(None));
}

fn finish(html: Option<Str>) {
    if let Some(job) = client(|client| client.active.take()) {
        (job.done)(html);
        start_next();
    }
}

fn on_message(data: &JsValue) {
    let get = |name: &str| Reflect::get(data, &name.into()).unwrap_or_default();
    let text = |name: &str| get(name).as_string().unwrap_or_default();
    let id = get("id").as_f64();
    if id.is_none() || id != client(|client| client.active.as_ref().map(|job| f64::from(job.id))) {
        return fail("returned a response for the wrong job");
    }
    match text("status").as_str() {
        "progress" => {
            let ms = if text("phase") == "highlighting" { HIGHLIGHT_TIMEOUT } else { INITIALIZATION_TIMEOUT };
            client(|client| client.arm(ms));
        }
        "success" => {
            let html = text("html");
            if utf16_len(&html) > MAX_CODE_HIGHLIGHT_OUTPUT_LENGTH as usize {
                return fail("exceeded its output limit");
            }
            finish(Some(html.into()));
        }
        "skipped" => {
            if text("reason") != "language" {
                web::console::warn_1(&format!("Arborium skipped a text because of its {}", text("reason")).into());
            }
            finish(None);
        }
        _ => fail(&format!("failed: {}", text("message"))),
    }
}

/// Nobody asked for a while: the worker goes, and its memory with it.
fn rest() {
    client(|client| {
        if client.active.is_none() && client.pending.is_empty() {
            client.terminate();
        }
    });
}

fn start_next() {
    let (job, too_old) = client(|client| {
        if client.active.is_some() {
            return (None, Vec::new());
        }
        client.idle = None;
        let mut too_old = Vec::new();
        while let Some(job) = client.pending.pop_front() {
            if now() - job.enqueued_at <= f64::from(MAX_QUEUE_AGE) {
                return (Some(job), too_old);
            }
            too_old.push(job);
        }
        if client.running.is_some() {
            client.idle = Some(Timer::after(IDLE_TIMEOUT, rest));
        }
        (None, too_old)
    });
    too_old.into_iter().for_each(|job| (job.done)(None));
    let Some(job) = job else { return };
    let sent = client(|client| {
        let ask = Object::new();
        Reflect::set(&ask, &"id".into(), &job.id.into())?;
        Reflect::set(&ask, &"language".into(), &job.language.into())?;
        Reflect::set(&ask, &"source".into(), &job.source.as_str().into())?;
        client.active = Some(job);
        client.arm(INITIALIZATION_TIMEOUT);
        client.worker()?.post_message(&ask)
    });
    if let Err(error) = sent {
        web::console::error_2(&"Failed to start Arborium highlight worker".into(), &error);
        client(Client::terminate);
        finish(None);
    }
}

fn cancel(id: u32) {
    // What the job holds is let go outside of `client`, as it may hold other guards.
    let (active, _waiting) = client(|client| {
        if client.active.as_ref().is_some_and(|job| job.id == id) {
            client.terminate();
            return (client.active.take(), None);
        }
        (None, client.take_pending(id))
    });
    if active.is_some() {
        start_next();
    }
}

fn expire(id: u32) {
    if let Some(job) = client(|client| client.take_pending(id)) {
        (job.done)(None);
    }
}

/// Colours `source`. `None` when it cannot be taken; `done` is not called then.
pub fn highlight_code_in_worker(
    language: &'static str,
    source: &Str,
    done: impl FnOnce(Option<Str>) + 'static,
) -> Option<JobGuard> {
    let length = utf16_len(source);
    if length >= MAX_CODE_HIGHLIGHT_SOURCE_LENGTH as usize {
        return None;
    }
    let id = client(|client| {
        let retained = client.pending.iter().chain(&client.active);
        let (jobs, waiting) = retained.fold((0, 0), |(jobs, length), job| (jobs + 1, length + job.length));
        if jobs >= MAX_RETAINED_JOBS || waiting + length > MAX_RETAINED_SOURCE_LENGTH {
            web::console::warn_1(&"Skipped Arborium highlighting because the worker queue is full".into());
            return None;
        }
        client.last_id += 1;
        let id = client.last_id;
        client.pending.push_back(Job {
            id,
            language,
            source: source.clone(),
            length,
            enqueued_at: now(),
            done: Box::new(done),
            timeout: Some(Timer::after(MAX_QUEUE_AGE, move || expire(id))),
        });
        Some(id)
    })?;
    start_next();
    Some(JobGuard(id))
}
