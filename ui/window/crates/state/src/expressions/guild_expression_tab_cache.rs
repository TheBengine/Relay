// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/state/GuildExpressionTabCache.ts

//! The lists of emojis and stickers in a community's settings, where it also stands who added each.

use base::wire::{Emoji, Field, Sticker, User};
use base::Id;
use indexmap::IndexMap;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::thread::LocalKey;

const MAX_GUILD_EXPRESSION_TAB_CACHE_ENTRIES: usize = 50;

trait Expression: Clone + 'static {
    fn id(&self) -> Id;
    fn user(&mut self) -> &mut Field<User>;
}
impl Expression for Emoji {
    fn id(&self) -> Id {
        self.id
    }
    fn user(&mut self) -> &mut Field<User> {
        &mut self.user
    }
}
impl Expression for Sticker {
    fn id(&self) -> Id {
        self.id
    }
    fn user(&mut self) -> &mut Field<User> {
        &mut self.user
    }
}

type Listener<T> = Rc<dyn Fn(&Rc<[T]>)>;

struct TabCache<T> {
    /// The one that was set last is last.
    lists: IndexMap<Id, Rc<[T]>>,
    next: u32,
    listeners: Vec<(Id, u32, Listener<T>)>,
}
impl<T> Default for TabCache<T> {
    fn default() -> Self {
        Self { lists: IndexMap::new(), next: 0, listeners: Vec::new() }
    }
}
type Cache<T> = LocalKey<RefCell<TabCache<T>>>;

thread_local! {
    static EMOJIS: RefCell<TabCache<Emoji>> = RefCell::default();
    static STICKERS: RefCell<TabCache<Sticker>> = RefCell::default();
}

fn set_cache<T: Expression>(cache: &'static Cache<T>, guild_id: Id, mut value: Vec<T>, should_notify: bool) {
    value.sort_by_key(|item| std::cmp::Reverse(item.id()));
    let list: Rc<[T]> = value.into();
    let listeners: Vec<Listener<T>> = cache.with_borrow_mut(|cache| {
        cache.lists.shift_remove(&guild_id);
        cache.lists.insert(guild_id, list.clone());
        while cache.lists.len() > MAX_GUILD_EXPRESSION_TAB_CACHE_ENTRIES {
            cache.lists.shift_remove_index(0);
        }
        let of_guild = cache.listeners.iter().filter(|(of, ..)| should_notify && *of == guild_id);
        of_guild.map(|(.., listener)| listener.clone()).collect()
    });
    listeners.iter().for_each(|listener| listener(&list));
}

/// Keeps who added what, which the event does not say; what nobody is known for is left out.
fn patch_from_gateway<T: Expression>(cache: &'static Cache<T>, guild_id: Id, updates: &[T]) {
    let mut users: HashMap<Id, Field<User>> = cache.with_borrow(|cache| {
        let known = cache.lists.get(&guild_id).into_iter().flat_map(|list| list.iter());
        known.map(|item| (item.id(), item.clone().user().clone())).collect()
    });
    let known = updates.iter().filter_map(|item| {
        let mut item = item.clone();
        if !item.user().is_present() {
            *item.user() = users.remove(&item.id()).filter(|user| user.is_present())?;
        }
        Some(item)
    });
    set_cache(cache, guild_id, known.collect(), true);
}

/// It stops listening when this is dropped.
#[must_use = "it stops listening when this is dropped"]
pub struct Subscription(Option<Box<dyn FnOnce()>>);
impl Drop for Subscription {
    fn drop(&mut self) {
        if let Some(stop) = self.0.take() {
            stop();
        }
    }
}

fn subscribe<T: 'static>(cache: &'static Cache<T>, guild_id: Id, listener: Listener<T>) -> Subscription {
    let id = cache.with_borrow_mut(|cache| {
        cache.next += 1;
        cache.listeners.push((guild_id, cache.next, listener));
        cache.next
    });
    Subscription(Some(Box::new(move || {
        let _ = cache.try_with(|cache| cache.borrow_mut().listeners.retain(|(_, of, _)| *of != id));
    })))
}

pub fn seed_guild_emoji_cache(guild_id: Id, emojis: &[Emoji]) {
    set_cache(&EMOJIS, guild_id, emojis.to_vec(), false);
}
pub fn seed_guild_sticker_cache(guild_id: Id, stickers: &[Sticker]) {
    set_cache(&STICKERS, guild_id, stickers.to_vec(), false);
}
pub fn subscribe_to_guild_emoji_updates(guild_id: Id, listener: impl Fn(&Rc<[Emoji]>) + 'static) -> Subscription {
    subscribe(&EMOJIS, guild_id, Rc::new(listener))
}
pub fn subscribe_to_guild_sticker_updates(guild_id: Id, listener: impl Fn(&Rc<[Sticker]>) + 'static) -> Subscription {
    subscribe(&STICKERS, guild_id, Rc::new(listener))
}
pub fn patch_guild_emoji_cache_from_gateway(guild_id: Id, updates: &[Emoji]) {
    patch_from_gateway(&EMOJIS, guild_id, updates);
}
pub fn patch_guild_sticker_cache_from_gateway(guild_id: Id, updates: &[Sticker]) {
    patch_from_gateway(&STICKERS, guild_id, updates);
}
