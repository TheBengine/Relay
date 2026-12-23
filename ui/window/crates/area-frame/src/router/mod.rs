// SPDX-License-Identifier: AGPL-3.0-or-later

//! Which page stands at which address, and who may see it.

mod guild_channel_router;
mod not_found_page;
pub mod pages;
pub mod redirects;
pub mod root_component;
pub mod routes;

use base::Id;
use router::{Params, Router};
use state::navigation::navigation::{RouteParams, RouterLocation};
use state::navigation::router_utils::try_intercept_channel_navigation_path;
use state::slots;
use std::rc::Rc;

/// The router goes where the stores ask, and tells them where it is.
pub fn register() {
    slots::NAVIGATE.fill(|path| router::transition_to(&path));
    slots::REPLACE_ROUTE.fill(|path| router::replace_with(&path));
    slots::ROUTER_PATH.fill(|()| Some(router::get_current_path().into()));
    slots::MARK_HISTORY_BOUNDARY.fill(|()| router::history().mark_boundary());
    slots::OPEN_ROLES_PAGE.fill(|guild| router::transition_to(&routes::guild_roles(guild)));
    router::on_intercept(try_intercept_channel_navigation_path);
}

fn tell_navigation(router: &Router) {
    let now = router.state();
    let params: Params = now.params();
    let id = |name: &str| params.get(name).and_then(|id| Id::parse(id));
    let at = &now.location;
    let location = RouterLocation { pathname: at.pathname().into(), search: at.search().into(), hash: at.hash().into() };
    let params = RouteParams {
        guild_id: id("guildId"),
        channel_id: id("channelId"),
        message_id: id("messageId"),
        thread_id: id("threadId"),
        thread_message_id: id("threadMessageId"),
    };
    state::navigation().update_from_router(location, params);
}

/// `Navigation.initialize(router)`
pub fn follow_router(router: &Rc<Router>) {
    rx::untracked(|| tell_navigation(router));
    let known = Rc::downgrade(router);
    router.subscribe(move || {
        if let Some(router) = known.upgrade() {
            rx::untracked(|| tell_navigation(&router));
        }
    });
}
