//! Chats kept in memory, so that opening one does not wait for its server.
//!
//! The newest page of each chat is read once in the background after its
//! community connects. From then on Relay's change feed keeps it up to date,
//! for communities that are not in use too. A page that is asked for again is
//! answered from here at once and compared with the server afterwards.
use super::*;
use std::time::{Duration, Instant};

/// Chats read ahead of time per community: unread and last read ones first.
const CHATS_PER_COMMUNITY: usize = 40;
/// Background reads at the same time, and the time between two starts.
const READS: usize = 2;
const SPACING: Duration = Duration::from_millis(60);
/// The chat that is opened first and the unread marks go before.
const HEAD_START: Duration = Duration::from_millis(1_500);
/// A read that was never answered.
const GIVE_UP: Duration = Duration::from_secs(20);
/// A kept page that was compared with the server this recently is not again.
const CHECKED_FOR: Duration = Duration::from_secs(20);

/// What is known without gaps about the end of one chat.
struct Chat {
    /// Every message from this sequence on is in `State::cache`.
    from: u64,
    /// There is nothing before `from`.
    whole: bool,
    checked: Instant,
}

struct Read {
    started: Instant,
    /// The chat changed meanwhile, so the page may be older than the cache.
    stale: bool,
}

#[derive(Default)]
pub(super) struct Kept {
    chats: HashMap<String, Chat>,
    queue: VecDeque<(CommandOrigin, Target)>,
    reads: HashMap<String, Read>,
    due: Option<Instant>,
    /// `<server>/<user>` whose chats were queued in this run.
    begun: HashSet<String>,
}

impl Kept {
    pub(super) fn forget(&mut self, server: &str) {
        let prefix = format!("{server}/");
        self.chats.retain(|key, _| !key.starts_with(&prefix));
        self.reads.retain(|key, _| !key.starts_with(&prefix));
        self.queue.retain(|(origin, _)| origin.server_id != server);
        self.begun.retain(|key| !key.starts_with(&prefix));
    }

    /// A message of this chat came, changed or went.
    pub(super) fn changed(&mut self, server: &str, target: &Target) {
        if let Some(read) = self.reads.get_mut(&target_key(server, target)) {
            read.stale = true;
        }
    }

    #[cfg(test)]
    pub(super) fn expect_for_test(&mut self, server: &str, target: &Target) {
        let read = Read { started: Instant::now(), stale: false };
        self.reads.insert(target_key(server, target), read);
    }

    pub(super) fn next(&mut self, now: Instant) -> Option<(CommandOrigin, Target)> {
        self.reads
            .retain(|_, read| now.duration_since(read.started) < GIVE_UP);
        if self.reads.len() >= READS || self.due.is_some_and(|due| now < due) {
            return None;
        }
        while let Some((origin, target)) = self.queue.pop_front() {
            let key = target_key(&origin.server_id, &target);
            if self.chats.contains_key(&key) || self.reads.contains_key(&key) {
                continue;
            }
            self.due = Some(now + SPACING);
            self.reads.insert(key, Read { started: now, stale: false });
            return Some((origin, target));
        }
        None
    }
}

/// `messages` are the newest of the chat and already in the cache. `known`
/// tells whether one of them was there before.
pub(super) fn keep(
    s: &mut State,
    server_id: &str,
    target: &Target,
    messages: &[Message],
    whole: bool,
    known: bool,
) {
    let key = target_key(server_id, target);
    let unreadable = messages.iter().any(|m| {
        matches!(
            s.protections.get(&format!("{server_id}/{}", m.id)),
            Some(Protection::Unavailable(_))
        )
    });
    if unreadable {
        s.kept.chats.remove(&key);
        return;
    }
    let first = messages.iter().map(|m| m.sequence).min().unwrap_or(0);
    // Without a message in common there may be others in between.
    let joined = s.kept.chats.get(&key).filter(|_| known);
    let (from, whole) = joined.map_or((first, whole), |old| {
        (first.min(old.from), whole || old.whole)
    });
    let checked = Instant::now();
    s.kept.chats.insert(key, Chat { from, whole, checked });
}

/// The newest `limit` messages, oldest first, when all of them are here.
fn newest(s: &State, server_id: &str, target: &Target, limit: usize) -> Option<Vec<Message>> {
    let key = target_key(server_id, target);
    let chat = s.kept.chats.get(&key)?;
    let list = s.cache.get(&key).map(Vec::as_slice).unwrap_or_default();
    let start = list.partition_point(|m| m.sequence < chat.from);
    let list = &list[start..];
    if list.len() < limit && !chat.whole {
        return None;
    }
    Some(list[list.len().saturating_sub(limit)..].to_vec())
}

/// Answers an opened chat from memory.
pub(super) fn open(
    core: &mut Core,
    server_id: &str,
    target: &Target,
    limit: u32,
) -> Option<Response> {
    let owner = origin(core, server_id)?;
    let allowed = match target {
        Target::Channel(_) => allowed_chat(core.server(server_id)?, &owner, target),
        Target::Direct(_) => true,
    };
    if !allowed {
        return None;
    }
    let list = state(|s| newest(s, server_id, target, limit as usize))?;
    let own = own_user_id(core, server_id);
    let answer = page_answer(core, server_id, &own, &list);
    check(core, server_id, target);
    Some(answer)
}

/// Compares a chat that was answered from memory with its server.
fn check(core: &mut Core, server_id: &str, target: &Target) {
    let now = Instant::now();
    let due = state(|s| {
        let chat = s.kept.chats.get_mut(&target_key(server_id, target))?;
        (now.duration_since(chat.checked) >= CHECKED_FOR).then(|| chat.checked = now)
    });
    if due.is_none() {
        return;
    }
    if let Some(owner) = origin(core, server_id) {
        let key = target_key(server_id, target);
        state(|s| s.kept.reads.insert(key, Read { started: now, stale: false }));
        let _ = core.send(Command::Preload { origin: owner, target: target.clone() });
    }
}

/// A community sent its state, which it does again and again.
pub(super) fn seen(core: &mut Core, server: &Bootstrap) {
    let key = format!("{}/{}", server.server_id, server.user.id);
    if !server.host_paused && state(|s| s.kept.begun.insert(key)) {
        connected(core, &server.server_id);
    }
}

/// Queues the chats of a community that are not here yet.
pub(super) fn connected(core: &mut Core, server_id: &str) {
    let (Some(owner), Some(server)) = (origin(core, server_id), core.server(server_id)) else {
        return;
    };
    let chats = chats_of(server);
    state(|s| {
        s.kept.queue.retain(|(origin, _)| origin.server_id != server_id);
        let missing: Vec<_> = chats
            .into_iter()
            .filter(|target| !s.kept.chats.contains_key(&target_key(server_id, target)))
            .map(|target| (owner.clone(), target))
            .collect();
        if !missing.is_empty() {
            s.kept.queue.extend(missing);
            s.kept.due = Some(Instant::now() + HEAD_START);
        }
    });
}

fn chats_of(server: &Bootstrap) -> Vec<Target> {
    let read_of = |target: &Target| {
        server.read_states.iter().find(|read| match target {
            Target::Channel(id) => read.channel_id.as_ref() == Some(id),
            Target::Direct(id) => read.peer_id.as_ref() == Some(id),
        })
    };
    let channels = server
        .channels
        .iter()
        .filter(|c| matches!(c.kind.as_str(), "text" | "announcement"))
        .map(|c| Target::Channel(c.id.clone()));
    let people = server
        .read_states
        .iter()
        .filter_map(|read| read.peer_id.clone())
        .map(Target::Direct);
    let mut chats: Vec<_> = channels
        .chain(people)
        .map(|target| {
            let read = read_of(&target);
            let unread = read.is_some_and(|read| read.unread_count > 0);
            (unread, read.map_or(0, |read| read.last_read_sequence), target)
        })
        .collect();
    chats.sort_by_key(|(unread, last, _)| std::cmp::Reverse((*unread, *last)));
    chats.truncate(CHATS_PER_COMMUNITY);
    chats.into_iter().map(|(_, _, target)| target).collect()
}

pub(super) fn tick(core: &mut Core) {
    // A call gets the whole connection.
    if super::super::voice::call_server().is_some() {
        return;
    }
    while let Some((owner, target)) = state(|s| s.kept.next(Instant::now())) {
        if origin(core, &owner.server_id).as_ref() != Some(&owner)
            || core.send(Command::Preload { origin: owner.clone(), target: target.clone() }).is_err()
        {
            state(|s| s.kept.reads.remove(&target_key(&owner.server_id, &target)));
        }
    }
}

pub(super) fn arrived(
    core: &mut Core,
    owner: &CommandOrigin,
    target: &Target,
    page: Option<&relay_protocol::HistoryPage>,
) {
    let server_id = owner.server_id.as_str();
    let Some(read) = state(|s| s.kept.reads.remove(&target_key(server_id, target))) else {
        return;
    };
    let Some(page) = page.filter(|_| !read.stale) else {
        return;
    };
    if origin(core, server_id).as_ref() != Some(owner)
        || page.messages.iter().any(|m| message_target(m, &owner.user_id) != *target)
    {
        return;
    }
    refreshed(core, server_id, target, page);
    // The window shows a channel as unread only once it knows the newest one.
    if let Target::Channel(id) = target {
        let unread = core.server(server_id).is_some_and(|server| {
            server
                .read_states
                .iter()
                .any(|read| read.channel_id.as_ref() == Some(id) && read.unread_count > 0)
        });
        if unread {
            channel_newest_changed(core, server_id, id);
        }
    }
}

/// Puts a page from the server in the cache and tells the page of the window
/// what is different.
fn refreshed(
    core: &mut Core,
    server_id: &str,
    target: &Target,
    page: &relay_protocol::HistoryPage,
) {
    let key = target_key(server_id, target);
    let whole = page.next_before.is_none();
    let first = page.messages.iter().map(|m| m.sequence).min();
    let first = if whole { Some(0) } else { first };
    let (seen, known, gone) = state(|s| {
        let cached = s.cache.get(&key).map(Vec::as_slice).unwrap_or_default();
        let in_page = |m: &Message| page.messages.iter().any(|new| new.id == m.id);
        let gone: Vec<String> = cached
            .iter()
            .filter(|m| first.is_some_and(|first| m.sequence >= first) && !in_page(m))
            .map(|m| m.id.clone())
            .collect();
        let known = cached.is_empty() || cached.iter().any(in_page);
        (s.kept.chats.contains_key(&key), known, gone)
    });
    for id in gone {
        deleted(core, server_id, target, &id);
    }
    if seen {
        messages_refreshed(core, server_id, target, &page.messages, true);
    } else {
        remember(server_id, &own_user_id(core, server_id), &page.messages);
    }
    state(|s| keep(s, server_id, target, &page.messages, whole, known));
}
