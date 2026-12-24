//! Stable Fluxer snowflakes for Relay's string ids, persisted per account.
//!
//! Fluxer's client keys read states, drafts and caches by snowflake, so a
//! Relay object must keep its snowflake across restarts. The map is stored as
//! `fluxer-ids.json` in the account's profile folder and written atomically.
//!
//! Fluxer's layout (`packages/snowflake/src/Snowflake.ts`) is a 42-bit
//! millisecond timestamp since `EPOCH_MS` shifted left by 22, then a 10-bit
//! worker id and a 12-bit sequence. The client reads only the timestamp bits,
//! so the bridge uses all 22 low bits as one sequence per millisecond.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Fluxer's snowflake epoch (1 January 2015 00:00 UTC), from
/// `packages/constants/src/Core.ts` (`FLUXER_EPOCH`).
pub const EPOCH_MS: u64 = 1_420_070_400_000;

/// Fluxer's `TIMESTAMP_SHIFT` (`WORKER_ID_BITS` 10 + `SEQUENCE_BITS` 12).
pub const TIMESTAMP_SHIFT: u32 = 22;

const SEQUENCE_MASK: u64 = (1 << TIMESTAMP_SHIFT) - 1;
const MAX_TIMESTAMP: u64 = u64::MAX >> TIMESTAMP_SHIFT;
const FILE_NAME: &str = "fluxer-ids.json";
const FORMAT_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Community,
    Channel,
    User,
    Message,
    Role,
    /// A one-to-one conversation. Key: `<server id>/<peer user id>`.
    DmChannel,
    /// A group conversation of the Friends service. Key: its channel id.
    GroupDm,
    Emoji,
    Sticker,
    Webhook,
    Attachment,
    Invite,
    /// Anything else an area needs a stable number for. Prefix the key with
    /// the area name, for example `voice/session/<id>`.
    Other,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    version: u32,
    entries: Vec<StoredEntry>,
}

#[derive(Serialize, Deserialize)]
struct StoredEntry {
    kind: Kind,
    relay_id: String,
    snowflake: u64,
}

pub struct IdMap {
    path: PathBuf,
    by_relay: HashMap<(Kind, String), u64>,
    by_snowflake: HashMap<u64, (Kind, String)>,
    /// Lowest sequence that may still be free, per millisecond since the epoch.
    next_sequence: HashMap<u64, u64>,
    dirty: bool,
}

impl IdMap {
    /// Load `dir/fluxer-ids.json`. A missing file gives an empty map. A file
    /// that does not parse, or that maps two ids to one snowflake, is renamed
    /// aside (`fluxer-ids.json.corrupt-<ms>`) and an empty map is used.
    pub fn open(dir: &Path) -> std::io::Result<IdMap> {
        let path = dir.join(FILE_NAME);
        let mut map = IdMap {
            path,
            by_relay: HashMap::new(),
            by_snowflake: HashMap::new(),
            next_sequence: HashMap::new(),
            dirty: false,
        };
        let bytes = match std::fs::read(&map.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(map),
            Err(error) => return Err(error),
        };
        let loaded = serde_json::from_slice::<Stored>(&bytes)
            .ok()
            .filter(|stored| stored.version == FORMAT_VERSION)
            .and_then(|stored| map.load_entries(stored.entries).then_some(()));
        if loaded.is_none() {
            map.by_relay.clear();
            map.by_snowflake.clear();
            map.next_sequence.clear();
            map.set_corrupt_file_aside()?;
        }
        Ok(map)
    }

    /// The snowflake for `(kind, relay_id)`. A new id gets the lowest free
    /// sequence in its creation millisecond, so ids allocated in order within
    /// one millisecond keep that order.
    pub fn snowflake(&mut self, kind: Kind, relay_id: &str, created_ms: u64) -> u64 {
        if let Some(&known) = self.by_relay.get(&(kind, relay_id.to_owned())) {
            return known;
        }
        let mut ms = created_ms.saturating_sub(EPOCH_MS).min(MAX_TIMESTAMP);
        let snowflake = loop {
            let mut sequence = self.next_sequence.get(&ms).copied().unwrap_or(0);
            while sequence <= SEQUENCE_MASK {
                let candidate = (ms << TIMESTAMP_SHIFT) | sequence;
                if candidate != 0 && !self.by_snowflake.contains_key(&candidate) {
                    break;
                }
                sequence += 1;
            }
            if sequence <= SEQUENCE_MASK {
                self.next_sequence.insert(ms, sequence + 1);
                break (ms << TIMESTAMP_SHIFT) | sequence;
            }
            self.next_sequence.insert(ms, SEQUENCE_MASK + 1);
            // This millisecond is full: use the next one. At the end of the
            // 42-bit range, start again from the epoch.
            ms = if ms < MAX_TIMESTAMP { ms + 1 } else { 0 };
        };
        self.by_relay.insert((kind, relay_id.to_owned()), snowflake);
        self.by_snowflake
            .insert(snowflake, (kind, relay_id.to_owned()));
        self.dirty = true;
        // The page keeps its own user's id and refuses to connect as another
        // one, so this id must be on disk before the page can learn it. A
        // failure is tried again with the next regular save.
        if kind == Kind::User && relay_id == crate::world::OWN_USER_KEY {
            let _ = self.save();
        }
        snowflake
    }

    pub fn relay_id(&self, snowflake: u64) -> Option<(Kind, &str)> {
        self.by_snowflake
            .get(&snowflake)
            .map(|(kind, relay_id)| (*kind, relay_id.as_str()))
    }

    /// The snowflake of an id seen before. Never creates one.
    pub fn existing(&self, kind: Kind, relay_id: &str) -> Option<u64> {
        self.by_relay.get(&(kind, relay_id.to_owned())).copied()
    }

    /// Write the map if it changed: a temporary file in the same folder,
    /// flushed, then renamed over `fluxer-ids.json`.
    pub fn save(&mut self) -> std::io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        let mut entries: Vec<StoredEntry> = self
            .by_snowflake
            .iter()
            .map(|(&snowflake, (kind, relay_id))| StoredEntry {
                kind: *kind,
                relay_id: relay_id.clone(),
                snowflake,
            })
            .collect();
        entries.sort_by_key(|entry| entry.snowflake);
        let bytes = serde_json::to_vec(&Stored {
            version: FORMAT_VERSION,
            entries,
        })
        .map_err(std::io::Error::other)?;
        let parent = self
            .path
            .parent()
            .ok_or_else(|| std::io::Error::other("invalid id map path"))?;
        std::fs::create_dir_all(parent)?;
        let temporary = parent.join(format!("{}.fluxer-ids-pending", uuid::Uuid::new_v4()));
        let result = (|| {
            let mut file = std::fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&temporary)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            replace(&temporary, &self.path)
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&temporary);
            return result;
        }
        self.dirty = false;
        Ok(())
    }

    /// False if the entries contradict each other.
    fn load_entries(&mut self, entries: Vec<StoredEntry>) -> bool {
        for entry in entries {
            if entry.snowflake == 0 || self.by_snowflake.contains_key(&entry.snowflake) {
                return false;
            }
            let key = (entry.kind, entry.relay_id);
            if self.by_relay.contains_key(&key) {
                return false;
            }
            let ms = entry.snowflake >> TIMESTAMP_SHIFT;
            let sequence = entry.snowflake & SEQUENCE_MASK;
            let next = self.next_sequence.entry(ms).or_insert(0);
            *next = (*next).max(sequence + 1);
            self.by_relay.insert(key.clone(), entry.snowflake);
            self.by_snowflake.insert(entry.snowflake, key);
        }
        true
    }

    fn set_corrupt_file_aside(&self) -> std::io::Result<()> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis())
            .unwrap_or(0);
        let mut aside = self
            .path
            .with_file_name(format!("{FILE_NAME}.corrupt-{stamp}"));
        let mut attempt = 0;
        while aside.exists() {
            attempt += 1;
            aside = self
                .path
                .with_file_name(format!("{FILE_NAME}.corrupt-{stamp}-{attempt}"));
        }
        std::fs::rename(&self.path, aside)
    }
}

/// `std::fs::rename` replaces an existing file on Windows and on Unix.
fn replace(source: &Path, destination: &Path) -> std::io::Result<()> {
    std::fs::rename(source, destination)
}

#[cfg(test)]
#[path = "ids_tests.rs"]
mod tests;
