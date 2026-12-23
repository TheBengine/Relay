// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/app/router/routes/{AppRoutes,AuthRoutes,AuthRootRoutes,RootRoutes,CallbackRoutes}.tsx

//! The table of pages. Left out: what is only for phones, for payments and for Fluxer's desktop app.

use super::guild_channel_router::GuildChannelRouter;
use super::not_found_page::NotFoundPage;
use super::redirects::*;
use super::root_component::{AuthRootComponent, RootComponent};
use super::routes;
use super::self_assignable_roles_page::SelfAssignableRolesPage;
use crate::layout::app_layout::AppLayout;
use crate::window::app_notification_badge::AppBadge;
use crate::layout::guilds_layout::GuildsLayout;
use base::constants::channel_constants::channel_types;
use base::Id;
use router::{replace_with, Entered, Route, RouteContext, RouteProps, Router};
use state::{runtime_config, slots};
use std::rc::Rc;
use view::prelude::*;

const NOT_FOUND: &str = "__notFound";
/// The layout of everything that is shown to nobody in particular; `window::app` asks whether it is there.
pub const AUTH_LAYOUT: &str = "authLayout";

fn id(props: &RouteProps, name: &str) -> Option<Id> {
    props.params.get(name).and_then(|id| Id::parse(id))
}

fn protected_app_layout(page: Node) -> Node {
    if !host::session::session().is_authenticated() {
        return Node::Empty;
    }
    jsx! { <><AppBadge /><AppLayout>{page}</AppLayout></> }
}

/// Pages that only phones have.
fn only_on_phones(_: RouteProps) -> Node {
    use_effect((), || replace_with(routes::ME));
    Node::Empty
}

fn me_page(_: RouteProps) -> Node {
    use_effect((), || {
        if state::selected_channel().selected_channel_ids().get(&Id::ME).is_some() {
            state::selected_channel().clear_guild_selection(Id::ME);
        }
    });
    let notes = personal_notes_home_path();
    use_effect(notes.clone(), move || {
        if let Some(notes) = notes {
            replace_with(&notes);
        }
    });
    slots::DM_LAYOUT.call(Node::Empty)
}

fn user_profile_page(props: RouteProps) -> Node {
    let user = id(&props, "userId");
    use_effect(user, move || match user {
        Some(user) => slots::OPEN_LINKED_PROFILE.call(slots::LinkedProfile { user, guild: None }),
        None => replace_with(routes::ME),
    });
    Node::Empty
}

/// The address of the page inside: as in the source, the pattern of a layout answers only its own address.
fn channels_layout(_: RouteProps, page: Node) -> Node {
    match router::use_params().get("guildId").and_then(|id| Id::parse(id)) {
        Some(Id::ME) => slots::DM_LAYOUT.call(page),
        Some(guild) => jsx! { <GuildChannelRouter guild={guild}>{page}</GuildChannelRouter> },
        None => Node::Empty,
    }
}

fn channel_page(_: RouteProps) -> Node {
    slots::CHANNEL_PAGE.call(())
}

fn threads_are_off(guild: Option<Id>) -> bool {
    host::gateway::connection().ready.get() && !state::thread_guilds().is_active(guild)
}

/// A heading is no page: its community is.
fn leave_category(context: &RouteContext) -> Entered {
    let id = |name| context.params.get(name).and_then(|id| Id::parse(id));
    let channel = id("channelId").and_then(|id| state::channels().get_channel(id));
    match id("guildId") {
        Some(guild) if channel.is_some_and(|channel| channel.kind == channel_types::GUILD_CATEGORY) => {
            Entered::redirect(routes::guild_channel(guild, None))
        }
        _ => Entered::Stay,
    }
}

fn enter_channel(context: &RouteContext) -> Entered {
    if !host::session::session().is_authenticated() {
        return Entered::Stay;
    }
    let param = |name| context.params.get(name).map(|value| value.as_str());
    if redirects_direct_message(param("guildId"), param("channelId")) {
        return Entered::redirect(routes::ME);
    }
    leave_category(context)
}

fn enter_thread_panel(context: &RouteContext) -> Entered {
    let guild = context.params.get("guildId").and_then(|id| Id::parse(id));
    if guild == Some(Id::ME) || threads_are_off(guild) {
        return Entered::NotFound;
    }
    leave_category(context)
}

fn thread_panel_page(props: RouteProps) -> Node {
    if threads_are_off(id(&props, "guildId")) {
        return jsx! { <NotFoundPage /> };
    }
    slots::CHANNEL_PAGE.call(())
}

fn app_pages() -> Route {
    let home = |id, path| Route::new(id).path(path).page(|_| slots::DM_LAYOUT.call(Node::Empty));
    let channel = Route::new("channel").path("/channels/:guildId/:channelId").on_enter(enter_channel).page(channel_page);
    let message = Route::new("message").path("/channels/:guildId/:channelId/:messageId");
    let thread = Route::new("threadPanel").path("/channels/:guildId/:channelId/threads/:threadId/:threadMessageId?");
    Route::new("appLayout").on_enter(require_authentication).layout(|_, page| protected_app_layout(page)).children([
        Route::new("notifications").path(routes::NOTIFICATIONS).page(only_on_phones),
        Route::new("you").path(routes::YOU).page(only_on_phones),
        Route::new("userProfile").path(routes::USER_PROFILE).page(user_profile_page),
        Route::new("guildsLayout").layout(|_, page| jsx! { <GuildsLayout>{page}</GuildsLayout> }).children([
            home("bookmarks", routes::BOOKMARKS),
            home("mentions", routes::MENTIONS),
            Route::new("me")
                .path(routes::ME)
                .on_enter(|_| personal_notes_home_path().map_or(Entered::Stay, Entered::redirect))
                .page(me_page),
            // Relay's servers have no list of communities to explore.
            Route::new("discover").path(routes::DISCOVER).on_enter(|_| Entered::redirect(default_landing_path())),
            Route::new("legacyDiscover").path(routes::LEGACY_DISCOVER).on_enter(|_| Entered::redirect(routes::DISCOVER)),
            Route::new("favorites")
                .path(routes::FAVORITES)
                .layout(|_, page| slots::FAVORITES_LAYOUT.call(page))
                .children([Route::new("favoritesChannel").path("/channels/@favorites/:channelId").page(channel_page)]),
            Route::new("channels").path("/channels/:guildId").layout(channels_layout).children([
                Route::new("guildMembers")
                    .path("/channels/:guildId/members")
                    .page(|props| id(&props, "guildId").map(|guild| slots::GUILD_MEMBERS_PAGE.call(guild)).unwrap_or_default()),
                Route::new("guildRoles").path("/channels/:guildId/roles").page(|props| {
                    id(&props, "guildId").map(|guild| jsx! { <SelfAssignableRolesPage guild_id={guild} /> }).unwrap_or_default()
                }),
                channel.children([
                    message.on_enter(enter_channel).page(channel_page),
                    thread.on_enter(enter_thread_panel).page(thread_panel_page),
                ]),
            ]),
        ]),
    ])
}

fn emails_only(context: &RouteContext) -> Entered {
    let without = runtime_config().get_snapshot_or_null().is_some_and(|known| !known.features.emails_enabled);
    if without { Entered::redirect(routes::LOGIN) } else { home_when_authenticated(context) }
}

fn open_invite(code: &str) {
    slots::ACCEPT_INVITE.call(code.to_owned().into());
}
fn open_theme(id: &str) {
    slots::OPEN_SHARED_THEME.call(id.to_owned().into());
}

/// Relay has one page for all of it, which reads the address itself.
fn start_pages() -> Route {
    let page = |id, path| Route::new(id).path(path).page(|_| slots::START_PAGE.call(()));
    let home = |id, path| Route::new(id).path(path).on_enter(|_| Entered::redirect(routes::ME));
    Route::new(AUTH_LAYOUT).layout(|_, page| page).children([
        page("login", routes::LOGIN).on_enter(authenticated_login_entry),
        page("ssoCallback", routes::SSO_CALLBACK),
        page("register", routes::REGISTER).on_enter(register_entry),
        page("oauthAuthorize", routes::OAUTH_AUTHORIZE).on_enter(require_authentication),
        home("inviteBase", "/invite"),
        home("themeBase", "/theme"),
        page("inviteRegister", routes::INVITE_REGISTER).on_enter(short_link("code", open_invite)),
        page("inviteLogin", routes::INVITE_LOGIN).on_enter(short_link("code", open_invite)),
        page("themeRegister", routes::THEME_REGISTER).on_enter(short_link("themeId", open_theme)),
        page("themeLogin", routes::THEME_LOGIN).on_enter(short_link("themeId", open_theme)),
        page("forgotPassword", routes::FORGOT_PASSWORD).on_enter(emails_only),
        page("recoverAccount", routes::RECOVER_ACCOUNT).on_enter(home_when_authenticated),
        page("resetPassword", routes::RESET_PASSWORD),
        page("emailRevert", routes::EMAIL_REVERT),
        page("verifyEmail", routes::VERIFY_EMAIL),
        page("authorizeIP", routes::AUTHORIZE_IP),
        home("pending", routes::PENDING),
        page("report", routes::REPORT),
    ])
}

fn root_pages() -> [Route; 4] {
    [
        Route::new("home").path(routes::HOME).on_enter(enter_default_landing),
        Route::new("app").path(routes::APP).on_enter(enter_default_landing),
        Route::new(NOT_FOUND).path(routes::NOT_FOUND).page(|_| jsx! { <NotFoundPage /> }),
        start_pages(),
    ]
}

/// The pages of the window once somebody is signed in.
pub fn app_router() -> Rc<Router> {
    let root = Route::new("__root").layout(|_, page| jsx! { <RootComponent>{page}</RootComponent> });
    Router::new(root.children(root_pages()).children([app_pages()]), NOT_FOUND)
}

/// The pages while nobody is: those of the window only say where to go afterwards.
pub fn auth_router() -> Rc<Router> {
    let signed_in = [
        ("signedInApp0", "/channels/*"),
        ("signedInApp1", routes::NOTIFICATIONS),
        ("signedInApp2", routes::YOU),
        ("signedInApp3", routes::BOOKMARKS),
        ("signedInApp4", routes::MENTIONS),
        ("signedInApp6", routes::USER_PROFILE),
    ];
    let signed_in = signed_in.map(|(id, path)| Route::new(id).path(path).on_enter(require_authentication));
    let root = Route::new("__root").layout(|_, page| jsx! { <AuthRootComponent>{page}</AuthRootComponent> });
    Router::new(root.children(root_pages()).children(signed_in), NOT_FOUND)
}
