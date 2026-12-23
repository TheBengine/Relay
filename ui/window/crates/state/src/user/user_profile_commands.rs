// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/commands/UserProfileCommands.tsx

use crate::app::endpoints;
use crate::slots::{UserProfileWindow, CLOSE_USER_PROFILES, USER_PROFILE};
use crate::user::profile::Profile;
use crate::user::profile_utils::warm_profile_badge_images;
use crate::{user_profile, users};
use base::wire::{ProfileBadgePreviewRequest, ProfileBadgePreviewResponse, ProfileWire};
use base::Id;
use host::http::{self, Abort, Error};
use host::log::Logger;
use std::cell::RefCell;
use std::collections::HashMap;
use std::future::poll_fn;
use std::rc::Rc;
use std::task::{Poll, Waker};

const LOGGER: Logger = Logger::new("UserProfiles");

type Answer = Result<Rc<Profile>, Error>;
type Key = (Id, Id);

/// A request that several wait for.
#[derive(Default)]
struct Pending {
    answer: RefCell<Option<Answer>>,
    waiting: RefCell<Vec<Waker>>,
}

thread_local! {
    static PENDING_REQUESTS: RefCell<HashMap<Key, Rc<Pending>>> = RefCell::default();
}

fn build_key(user_id: Id, guild_id: Option<Id>) -> Key {
    (user_id, guild_id.unwrap_or(Id::ME))
}

fn profile_scope(guild_id: Option<Id>) -> String {
    guild_id.map(|guild| format!(" in guild {guild}")).unwrap_or_default()
}

async fn request_profile(user_id: Id, guild_id: Option<Id>) -> Result<ProfileWire, Error> {
    http::get(endpoints::user_profile(user_id))
        .query_if("guild_id", guild_id)
        .query("with_mutual_friends", true)
        .query("with_mutual_guilds", true)
        .send()
        .await
}

fn store_profile(profile: &ProfileWire, guild_id: Option<Id>) -> Rc<Profile> {
    rx::batch(|| {
        if let Some(user) = profile.user.value() {
            users().handle_user_update(user, false);
        }
        let record = Rc::new(Profile::new(profile, guild_id));
        warm_profile_badge_images(&record.profile_badges);
        user_profile().handle_profile_create(record.clone());
        record
    })
}

/// The profile as it is known, or from the server. Who asks while it is on its way gets the same answer.
pub async fn fetch(user_id: Id, guild_id: Option<Id>) -> Answer {
    if let Some(known) = rx::untracked(|| user_profile().get_profile(user_id, guild_id)) {
        return Ok(known);
    }
    let key = build_key(user_id, guild_id);
    let running = PENDING_REQUESTS.with_borrow(|requests| requests.get(&key).cloned());
    let pending = running.unwrap_or_else(|| {
        let pending = Rc::new(Pending::default());
        PENDING_REQUESTS.with_borrow_mut(|requests| requests.insert(key, pending.clone()));
        let told = pending.clone();
        view::spawn(async move {
            let answer = request_profile(user_id, guild_id).await.map(|profile| store_profile(&profile, guild_id));
            PENDING_REQUESTS.with_borrow_mut(|requests| requests.remove(&key));
            *told.answer.borrow_mut() = Some(answer);
            told.waiting.take().into_iter().for_each(Waker::wake);
        });
        pending
    });
    let answer = poll_fn(|context| match pending.answer.borrow().clone() {
        Some(answer) => Poll::Ready(answer),
        None => {
            pending.waiting.borrow_mut().push(context.waker().clone());
            Poll::Pending
        }
    })
    .await;
    if let Err(error) = &answer {
        LOGGER.error(format!("Failed to fetch profile for user {user_id}{}: {}", profile_scope(guild_id), error.message));
    }
    answer
}

pub async fn preview_badges(settings: &ProfileBadgePreviewRequest, signal: Option<&Abort>) -> Result<ProfileBadgePreviewResponse, Error> {
    let request = http::post(endpoints::USER_PROFILE_BADGES_PREVIEW).json(settings);
    let request = match signal {
        Some(signal) => request.abort(signal),
        None => request,
    };
    request.send().await
}

pub fn invalidate(user_id: Id, guild_id: Option<Id>) {
    LOGGER.debug(format!("Invalidating cached profile for user {user_id}{}", profile_scope(guild_id)));
    user_profile().handle_profile_invalidate(user_id, guild_id);
    PENDING_REQUESTS.with_borrow_mut(|requests| requests.remove(&build_key(user_id, guild_id)));
}

pub fn clear_current_user_profiles() {
    LOGGER.debug("Clearing cached profiles for current user");
    user_profile().handle_profiles_clear();
    if let Some(own) = rx::untracked(|| users().current_user_id()) {
        PENDING_REQUESTS.with_borrow_mut(|requests| requests.retain(|key, _| key.0 != own));
    }
}

pub fn can_open_user_profile_surface() -> bool {
    host::session::session().token().is_some()
        && host::gateway::connection::connection().connected.get()
        && true /* WAITS initialization().can_navigate_to_protected_routes() */
}

pub fn close_user_profile_surfaces() {
    CLOSE_USER_PROFILES.call(());
}

pub fn open_user_profile(user_id: Id, guild_id: Option<Id>, auto_focus_note: bool) -> bool {
    if !rx::untracked(can_open_user_profile_surface) {
        LOGGER.debug(format!("Skipping profile open while protected routes are unavailable for user {user_id}{}", profile_scope(guild_id)));
        return false;
    }
    USER_PROFILE.call(UserProfileWindow { user_id, guild_id, auto_focus_note });
    true
}

pub async fn open_linked_user_profile(user_id: Id, guild_id: Option<Id>, auto_focus_note: bool) -> bool {
    rx::untracked(can_open_user_profile_surface)
        && fetch(user_id, guild_id).await.is_ok()
        && open_user_profile(user_id, guild_id, auto_focus_note)
}
