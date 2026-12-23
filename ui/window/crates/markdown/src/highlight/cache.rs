// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/code_highlighting/utils/ArboriumHighlighting.ts

//! Code that was coloured once is not coloured again, and one text shown in
//! several places is coloured once. Not here yet: keeping it over a restart.

use super::escape_code_html;
use super::languages::{resolve_highlight_language, PLAIN_TEXT};
use super::worker_client::{highlight_code_in_worker, JobGuard};
use base::text::utf16_len;
use markdown_ast::Lru;
use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;

const MAX_ENTRIES: usize = 128;
const MAX_SOURCE_LENGTH: usize = 16 * 1024;
const MAX_OUTPUT_LENGTH: usize = 32 * 1024;
const MAX_BYTES: usize = 4 * 1024 * 1024;

type Key = (&'static str, Str);
type Waiting = Rc<dyn Fn(Option<Str>)>;

#[derive(Default)]
struct Entry {
    html: Option<Str>,
    waiting: Vec<(u32, Waiting)>,
    job: Option<JobGuard>,
}

struct Kept {
    entry: Rc<RefCell<Entry>>,
    bytes: usize,
}

#[derive(Default)]
struct Cache {
    entries: Lru<Key, Kept>,
    bytes: usize,
    last_id: u32,
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::default();
}

impl Cache {
    fn insert(&mut self, key: Key, entry: Rc<RefCell<Entry>>, bytes: usize) {
        self.remove(&key);
        self.bytes += bytes;
        self.entries.set(key, Kept { entry, bytes });
        while self.entries.len() > MAX_ENTRIES || self.bytes > MAX_BYTES {
            let Some((_, oldest)) = self.entries.pop_oldest() else { break };
            self.bytes -= oldest.bytes;
        }
    }

    fn remove(&mut self, key: &Key) {
        if let Some(kept) = self.entries.remove(key) {
            self.bytes -= kept.bytes;
        }
    }

    fn holds(&self, key: &Key, entry: &Rc<RefCell<Entry>>) -> bool {
        self.entries.peek(key).is_some_and(|kept| Rc::ptr_eq(&kept.entry, entry))
    }
}

fn cache<R>(f: impl FnOnce(&mut Cache) -> R) -> R {
    CACHE.with(|cache| f(&mut cache.borrow_mut()))
}

fn finished(key: &Key, entry: &Rc<RefCell<Entry>>, html: Option<Str>) {
    let waiting = {
        let mut entry = entry.borrow_mut();
        entry.html = html.clone();
        std::mem::take(&mut entry.waiting)
    };
    cache(|cache| {
        if !cache.holds(key, entry) {
            return;
        }
        match html.as_deref().map(utf16_len) {
            Some(length) if length <= MAX_OUTPUT_LENGTH => {
                cache.insert(key.clone(), entry.clone(), (utf16_len(&key.1) + length) * 2);
            }
            _ => cache.remove(key),
        }
    });
    for (_, waiting) in waiting {
        waiting(html.clone());
    }
}

/// Asks for colours. Dropping the answer stops waiting, and the work too when nobody else waits.
fn load(key: Key, done: impl Fn(Option<Str>) + 'static) -> Option<Cleanup> {
    let length = utf16_len(&key.1);
    if length > MAX_SOURCE_LENGTH {
        let job = highlight_code_in_worker(key.0, &key.1, done)?;
        return Some(Cleanup::new(move || drop(job)));
    }
    let known = cache(|cache| cache.entries.get(&key).map(|kept| kept.entry.clone()));
    let id = cache(|cache| {
        cache.last_id += 1;
        cache.last_id
    });
    let entry = match known {
        Some(entry) => {
            entry.borrow_mut().waiting.push((id, Rc::new(done)));
            entry
        }
        None => {
            let entry = Rc::new(RefCell::new(Entry { waiting: vec![(id, Rc::new(done))], ..Entry::default() }));
            cache(|cache| cache.insert(key.clone(), entry.clone(), length * 2));
            let job = highlight_code_in_worker(key.0, &key.1, with!((key, entry) move |html| finished(&key, &entry, html)));
            match job {
                Some(job) => entry.borrow_mut().job = Some(job),
                None => finished(&key, &entry, None),
            }
            entry
        }
    };
    Some(Cleanup::new(move || {
        let job = {
            let mut entry = entry.borrow_mut();
            let count = entry.waiting.len();
            entry.waiting.retain(|(waiting, _)| *waiting != id);
            (count > 0 && entry.waiting.is_empty()).then(|| entry.job.take())
        };
        if let Some(job) = job {
            cache(|cache| {
                if cache.holds(&key, &entry) {
                    cache.remove(&key);
                }
            });
            drop(job);
        }
    }))
}

fn key(language: Option<&str>, source: &Str) -> Option<Key> {
    let language = resolve_highlight_language(language?).filter(|language| *language != PLAIN_TEXT)?;
    (!source.is_empty()).then(|| (language, source.clone()))
}

fn retained(key: &Key) -> Option<Str> {
    cache(|cache| cache.entries.peek(key).and_then(|kept| kept.entry.borrow().html.clone()))
}

/// The code as HTML: escaped at first, coloured as soon as that is done.
pub fn use_highlighted_html(language: Option<Str>, source: Str) -> Str {
    let escaped: Str = use_memo(source.clone(), || escape_code_html(&source).into());
    let key = key(language.as_deref(), &source);
    let html = use_state(|| key.as_ref().and_then(retained).unwrap_or_else(|| escaped.clone()));
    use_effect((language, source), move || {
        let Some(key) = key else {
            html.set(escaped);
            return None;
        };
        if let Some(known) = retained(&key) {
            cache(|cache| {
                cache.entries.get(&key);
            });
            html.set(known);
            return None;
        }
        html.set(escaped);
        load(key, move |coloured| {
            if let Some(coloured) = coloured {
                html.set(coloured);
            }
        })
    });
    html.get()
}
