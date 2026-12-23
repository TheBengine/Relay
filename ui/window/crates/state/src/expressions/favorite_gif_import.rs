// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/state/FavoriteGifImport.ts

use crate::expressions::favorite_gif_commands::resolve_gif_urls;
use crate::favorite_gif;
use base::constants::limit_constants::MAX_FAVORITE_GIFS;
use base::Str;
use host::account_work::{self, Phase};
use host::timers::sleep;
use indexmap::IndexSet;
use rx::Obs;
use std::cell::Cell;
use std::collections::HashSet;
use ui_base::theme::attachment_cdn_url::parse_url;

const RESOLVE_BATCH_SIZE: usize = 100;
const BATCH_DELAY_MS: f64 = 700.0;

/// Takes in a list of addresses, a hundred at a time.
#[derive(Default)]
pub struct FavoriteGifImportStore {
    is_running: Obs<bool>,
    is_done: Obs<bool>,
    total_to_import: Obs<usize>,
    processed_count: Obs<usize>,
    imported_count: Obs<usize>,
    skipped_count: Obs<usize>,
    run: Cell<u32>,
}

rx::store!(pub fn favorite_gif_import() -> FavoriteGifImportStore = FavoriteGifImportStore::default(););

fn is_valid_url(value: &str) -> bool {
    parse_url(value).is_some_and(|url| matches!(&*url.protocol(), "http:" | "https:"))
}

impl FavoriteGifImportStore {
    pub fn is_running(&self) -> bool {
        self.is_running.get()
    }
    pub fn is_done(&self) -> bool {
        self.is_done.get()
    }
    pub fn total_to_import(&self) -> usize {
        self.total_to_import.get()
    }
    pub fn processed_count(&self) -> usize {
        self.processed_count.get()
    }
    pub fn imported_count(&self) -> usize {
        self.imported_count.get()
    }
    pub fn skipped_count(&self) -> usize {
        self.skipped_count.get()
    }

    pub fn progress(&self) -> f64 {
        match self.total_to_import.get() {
            0 => 0.0,
            total => self.processed_count.get() as f64 / total as f64,
        }
    }

    fn begin(&self, is_running: bool, total: usize) {
        rx::batch(|| {
            self.is_running.set(is_running);
            self.is_done.set(false);
            self.total_to_import.set(total);
            self.processed_count.set(0);
            self.imported_count.set(0);
            self.skipped_count.set(0);
        });
    }

    pub fn reset(&self) {
        self.run.set(self.run.get().wrapping_add(1));
        self.begin(false, 0);
    }

    pub fn cancel_import(&self) {
        self.is_running.set(false);
    }

    pub async fn start_import(&self, raw_text: &str) {
        if self.is_running.get_untracked() {
            return;
        }
        let lines = raw_text.split('\n').map(str::trim).filter(|line| !line.is_empty() && is_valid_url(line));
        let unique_urls: Vec<Str> =
            lines.collect::<IndexSet<_>>().into_iter().map(|line| line.to_string().into()).collect();
        if unique_urls.is_empty() {
            return;
        }
        let run = self.run.get();
        self.begin(true, unique_urls.len());
        let mut batches = unique_urls.chunks(RESOLVE_BATCH_SIZE).peekable();
        while let Some(batch) = batches.next().filter(|_| self.is_running.get_untracked()) {
            if !self.import_batch(batch, run).await {
                return;
            }
            if batches.peek().is_some() && self.is_running.get_untracked() {
                sleep(BATCH_DELAY_MS).await;
            }
        }
        if run != self.run.get() {
            return;
        }
        rx::batch(|| {
            self.is_running.set(false);
            self.is_done.set(true);
        });
    }

    /// Answers `false` when the account changed meanwhile.
    async fn import_batch(&self, batch: &[Str], run: u32) -> bool {
        let store = favorite_gif();
        let known_urls = || -> HashSet<Str> {
            rx::untracked(|| store.favorite_gifs()).iter().map(|entry| entry.url.clone()).collect()
        };
        let existing = known_urls();
        let room = (MAX_FAVORITE_GIFS as usize).saturating_sub(rx::untracked(|| store.total_count()));
        let to_resolve: Vec<Str> = batch.iter().filter(|url| !existing.contains(*url)).take(room).cloned().collect();
        let mut skipped = batch.len() - to_resolve.len();
        let resolved = match resolve_gif_urls(&to_resolve).await {
            Ok(resolved) => resolved,
            Err(_) => {
                skipped += to_resolve.len();
                Vec::new()
            }
        };
        if run != self.run.get() {
            return false;
        }
        let mut current = known_urls();
        let found = resolved.len();
        let unique: Vec<_> = resolved.into_iter().filter(|entry| current.insert(entry.url.clone())).collect();
        skipped += found - unique.len();
        rx::batch(|| {
            if !unique.is_empty() {
                let known = rx::untracked(|| store.favorite_gifs());
                store.replace_all(known.iter().map(|entry| &**entry).chain(&unique));
            }
            self.processed_count.update(|count| *count += batch.len());
            self.imported_count.update(|count| *count += unique.len());
            self.skipped_count.update(|count| *count += skipped);
        });
        true
    }
}

pub fn start() {
    std::mem::forget(account_work::on_transition(|phase, _| {
        if phase == Phase::Suspend {
            favorite_gif_import().reset();
        }
    }));
}
