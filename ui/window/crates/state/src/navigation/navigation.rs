// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/navigation/state/Navigation.ts

use crate::navigation::{router_utils, routes};
use base::{Id, Str};
use host::log::Logger;
use router::Router;
use rx::Obs;
use std::rc::Rc;

const LOGGER: Logger = Logger::new("Navigation");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NavigationMode {
    #[default]
    Push,
    Replace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavigationContext {
    Dm,
    Favorites,
    Guild,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RouterLocation {
    pub pathname: Str,
    pub search: Str,
    pub hash: Str,
}

/// What the path of the innermost route names.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RouteParams {
    pub guild_id: Option<Id>,
    pub channel_id: Option<Id>,
    pub message_id: Option<Id>,
    pub thread_id: Option<Id>,
    pub thread_message_id: Option<Id>,
}

#[derive(Default)]
pub struct NavigationStore {
    guild_id: Obs<Option<Id>>,
    channel_id: Obs<Option<Id>>,
    message_id: Obs<Option<Id>>,
    thread_id: Obs<Option<Id>>,
    thread_message_id: Obs<Option<Id>>,
    current_location: Obs<Option<RouterLocation>>,
}

impl NavigationStore {
    pub fn guild_id(&self) -> Option<Id> {
        self.guild_id.get()
    }
    pub fn channel_id(&self) -> Option<Id> {
        self.channel_id.get()
    }
    pub fn message_id(&self) -> Option<Id> {
        self.message_id.get()
    }
    pub fn thread_id(&self) -> Option<Id> {
        self.thread_id.get()
    }
    pub fn thread_message_id(&self) -> Option<Id> {
        self.thread_message_id.get()
    }
    pub fn current_location(&self) -> Option<RouterLocation> {
        self.current_location.get()
    }

    /// `Router.ts`: from now on what is selected follows the address. Once, when the table of pages is there.
    pub fn initialize(&'static self, router: Rc<Router>) {
        let update = move |router: &Router| {
            let state = router.state();
            let at = &state.location;
            let location = RouterLocation { pathname: at.pathname().into(), search: at.search().into(), hash: at.hash().into() };
            let params = state.params();
            let id = |name| params.get(name).and_then(|id| Id::parse(id));
            let params = RouteParams {
                guild_id: id("guildId"),
                channel_id: id("channelId"),
                message_id: id("messageId"),
                thread_id: id("threadId"),
                thread_message_id: id("threadMessageId"),
            };
            self.update_from_router(location, params);
        };
        update(&router);
        let own = Rc::downgrade(&router);
        router.subscribe(move || {
            if let Some(router) = own.upgrade() {
                update(&router);
            }
        });
        crate::navigation_side_effects().initialize();
    }

    /// No match: no `params`.
    pub fn update_from_router(&self, location: RouterLocation, params: RouteParams) {
        rx::batch(|| {
            self.current_location.set(Some(location));
            self.guild_id.set(params.guild_id);
            self.channel_id.set(params.channel_id);
            self.message_id.set(params.message_id);
            self.thread_id.set(params.thread_id);
            self.thread_message_id.set(params.thread_message_id);
        });
    }

    pub fn pathname(&self) -> Str {
        self.current_location.with(|location| location.as_ref().map(|location| location.pathname.clone())).unwrap_or_default()
    }

    pub fn context(&self) -> NavigationContext {
        match self.guild_id() {
            None | Some(Id::ME) => NavigationContext::Dm,
            Some(Id::FAVORITES) => NavigationContext::Favorites,
            Some(_) => NavigationContext::Guild,
        }
    }

    pub fn navigate_to_guild(&self, guild_id: Id, channel_id: Option<Id>, message_id: Option<Id>, mode: NavigationMode) {
        let path = match (channel_id, message_id) {
            (Some(channel), Some(message)) => routes::channel_message(guild_id, channel, message),
            _ => routes::guild_channel(guild_id, channel_id),
        };
        self.apply_navigation("navigateToGuild", path, mode);
    }

    pub fn navigate_to_dm(&self, channel_id: Option<Id>, message_id: Option<Id>, mode: NavigationMode) {
        let path = match (channel_id, message_id) {
            (Some(channel), Some(message)) => routes::dm_channel_message(channel, message),
            (Some(channel), None) => routes::dm_channel(channel),
            _ => routes::ME.into(),
        };
        self.apply_navigation("navigateToDM", path, mode);
    }

    pub fn navigate_to_discover(&self, mode: NavigationMode) {
        self.apply_navigation("navigateToDiscover", routes::DISCOVER.into(), mode);
    }

    pub fn navigate_to_favorites(&self, channel_id: Option<Id>, message_id: Option<Id>, mode: NavigationMode) {
        let path = match (channel_id, message_id) {
            (Some(channel), Some(message)) => routes::favorites_channel_message(channel, message),
            (Some(channel), None) => routes::favorites_channel(channel),
            _ => routes::FAVORITES.into(),
        };
        self.apply_navigation("navigateToFavorites", path, mode);
    }

    pub fn clear_message_id_for_channel(&self, channel_id: Id, mode: NavigationMode) {
        if self.channel_id() != Some(channel_id) || self.message_id().is_none() {
            return;
        }
        let path = match (self.context(), self.guild_id()) {
            (NavigationContext::Dm, _) => routes::dm_channel(channel_id),
            (NavigationContext::Favorites, _) => routes::favorites_channel(channel_id),
            (NavigationContext::Guild, Some(guild_id)) => routes::guild_channel(guild_id, Some(channel_id)),
            (NavigationContext::Guild, None) => return,
        };
        self.apply_navigation("clearMessageIdForChannel", path, mode);
    }

    fn apply_navigation(&self, why: &str, path: Str, mode: NavigationMode) {
        LOGGER.debug(format!("{why}: {path} ({mode:?})"));
        match mode {
            NavigationMode::Replace => router_utils::replace_with(path),
            NavigationMode::Push => router_utils::transition_to(path),
        }
    }
}

rx::store!(pub fn navigation() -> NavigationStore = NavigationStore::default(););
