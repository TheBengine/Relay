// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/GuildBansTab.tsx and ui/action_menu/BannedUserContextMenu.tsx

use super::ban_details_modal::BanDetailsModal;
use super::user_list_item::UserListItem;
use crate::said;
use base::{texts, tr, Id};
use css::MemberListStyles as styles;
use icons::{MagnifyingGlassIcon, ProhibitIcon, Weight};
use state::guild::guild_commands::{self, GuildBan};
use state::user::{avatar_utils, nickname_utils};
use ui::action_menu::context_menu_icons::{RevokeBanIcon, ViewDetailsIcon};
use ui::action_menu::{use_context_menu_trigger, MenuGroup, MenuItem};
use ui::commands::{context_menu_commands, modal_commands, toast_commands};
use ui::components::form::Input;
use ui::components::Spinner;
use ui::dialogs::alerts::show_generic_error_modal_later;
use ui::dialogs::shared::status_slate::StatusSlate;
use ui::dialogs::ConfirmModal;
use ui::ButtonVariant;
use ui_base::theme::rem_from_px;
use view::prelude::*;

fn untruncated_name(ban: &GuildBan) -> Str {
    ban.user.global_name.clone().filter(|name| !name.is_empty()).unwrap_or_else(|| ban.user.username.clone())
}

fn untruncated_tag(ban: &GuildBan) -> Str {
    if ban.user.tag.is_empty() { format!("{}#{:0>4}", ban.user.username, ban.user.discriminator).into() } else { ban.user.tag.clone() }
}

pub fn ban_name(ban: &GuildBan) -> Str {
    nickname_utils::format_nickname_for_streamer_mode(&untruncated_name(ban))
}

pub fn ban_tag(ban: &GuildBan) -> Str {
    nickname_utils::format_tag_for_streamer_mode(&untruncated_tag(ban))
}

pub fn ban_avatar(ban: &GuildBan) -> Str {
    avatar_utils::get_user_avatar_url(ban.user.id, ban.user.avatar.as_deref(), false, None)
}

/// How well a text fits: the same, begins with it, has a word that does, has it somewhere.
fn rank(text: &str, query: &str) -> Option<u8> {
    let text = text.to_lowercase();
    if text == query {
        Some(0)
    } else if text.starts_with(query) {
        Some(1)
    } else if text.contains(&format!(" {query}")) {
        Some(2)
    } else {
        text.contains(query).then_some(3)
    }
}

/// The best first, then by name.
fn matching(bans: &[GuildBan], query: &str) -> Vec<GuildBan> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return bans.to_vec();
    }
    let rank_of = |ban: &GuildBan| {
        if ban.user.id.to_string() == query {
            return Some(0);
        }
        let texts = [untruncated_name(ban), ban.user.username.clone(), untruncated_tag(ban), ban.reason.clone().unwrap_or_default()];
        texts.iter().filter_map(|text| rank(text, &query)).min()
    };
    let mut found: Vec<(u8, GuildBan)> = bans.iter().filter_map(|ban| Some((rank_of(ban)?, ban.clone()))).collect();
    found.sort_by_key(|(rank, ban)| (*rank, untruncated_name(ban).to_lowercase()));
    found.into_iter().map(|(_, ban)| ban).collect()
}

#[component]
fn BannedUserContextMenu(ban: GuildBan, on_close: Callback, on_revoke: Callback) -> Node {
    let details = with!((on_close, on_revoke) move || {
        on_close.run();
        let (ban, on_revoke) = (ban.clone(), on_revoke.clone());
        modal_commands::push(move || jsx! { <BanDetailsModal ban={ban.clone()} onRevoke={on_revoke.clone()} /> });
    });
    let revoke = move || {
        on_close.run();
        on_revoke.run();
    };
    jsx! {
        <>
            <MenuGroup data-flx="ui.action-menu.banned-user-context-menu.menu-group">
                <MenuItem icon={jsx! { <ViewDetailsIcon /> }} onClick={details} data-flx="ui.action-menu.banned-user-context-menu.menu-item.view-details">
                    {said(tr!("View details"))}
                </MenuItem>
            </MenuGroup>
            <MenuGroup data-flx="ui.action-menu.banned-user-context-menu.menu-group--2">
                <MenuItem icon={jsx! { <RevokeBanIcon /> }} danger onClick={revoke} data-flx="ui.action-menu.banned-user-context-menu.menu-item.revoke-ban">
                    {said(tr!("Revoke ban"))}
                </MenuItem>
            </MenuGroup>
        </>
    }
}

/// Asks first, then takes the ban back and calls `after`.
fn revoke_ban(guild_id: Id, ban: &GuildBan, after: Callback) {
    let (user_id, name) = (ban.user.id, ban_name(ban));
    let run = with!((name) move |_: bool| {
        let (name, after) = (name.clone(), after.clone());
        ui::utils::work(async move {
            match guild_commands::unban_member(guild_id, user_id).await {
                Ok(()) => {
                    toast_commands::success(tr!("Revoked ban for {name}", name));
                    after.run();
                }
                Err(_) => show_generic_error_modal_later(Some(tr!("Couldn't revoke ban")), texts::TRY_AGAIN_IN_A_MOMENT),
            }
        })
    });
    let run = Callback::new(run);
    modal_commands::push(move || {
        let description = jsx! {
            <div data-flx="guild.guild-tabs.guild-bans-tab.handle-unban.div">
                {said("Are you sure you want to revoke the ban for ")}
                <strong data-flx="guild.guild-tabs.guild-bans-tab.handle-unban.strong">{said(name.clone())}</strong>
                {said("? They will be able to rejoin the community.")}
            </div>
        };
        jsx! {
            <ConfirmModal title={tr!("Revoke ban")} description={description} primaryText={tr!("Revoke ban")} primaryVariant={ButtonVariant::Danger}
                secondaryText={texts::CANCEL} onPrimary={run.clone()} />
        }
    });
}

#[component]
pub fn GuildBansTab(guild_id: Id) -> Node {
    let bans = use_state(Vec::<GuildBan>::new);
    let is_loading = use_state(|| true);
    let search_query = use_state(Str::default);
    let active_menu_user = use_state(|| None::<Id>);
    let menu = use_context_menu_trigger();
    let fetch = Callback::new(move |()| {
        is_loading.set(true);
        view::spawn(async move {
            match guild_commands::fetch_bans(guild_id).await {
                Ok(fetched) => bans.set(fetched),
                Err(_) => show_generic_error_modal_later(Some(tr!("Couldn't load bans")), texts::TRY_AGAIN_IN_A_MOMENT),
            }
            is_loading.set(false);
        });
    });
    use_effect(guild_id, with!((fetch) move || fetch.run()));
    if is_loading.get() {
        return jsx! {
            <div className={styles::loadingContainer} data-flx="guild.guild-tabs.guild-bans-tab.loading-container">
                <Spinner data-flx="guild.guild-tabs.guild-bans-tab.spinner" />
                <p className={styles::loadingText} data-flx="guild.guild-tabs.guild-bans-tab.loading-text">{said(tr!("Loading banned users"))}</p>
            </div>
        };
    }
    let query = search_query.get();
    let filtered = bans.with(|bans| matching(bans, &query));
    let has_bans = !bans.with(Vec::is_empty);
    let count = filtered.len();
    let items: Vec<Node> = filtered.into_iter().enumerate().map(|(index, ban)| {
        let user = ban.user.id;
        let open_menu = with!((ban, fetch) move |(event, from_button): (MouseEvent, bool)| {
            active_menu_user.set(from_button.then_some(user));
            let revoke = Callback::new(with!((ban, fetch) move |()| revoke_ban(guild_id, &ban, fetch.clone())));
            let ban = ban.clone();
            let render = move |close: Callback| jsx! { <BannedUserContextMenu ban={ban.clone()} onClose={close} onRevoke={revoke.clone()} /> };
            context_menu_commands::open_from_event(&event, render, menu.with_tracking(Default::default()));
        });
        jsx! {
            <Fragment key={user.0}>
                <UserListItem avatarUrl={ban_avatar(&ban)} displayName={ban_name(&ban)} tag={ban_tag(&ban)}
                    isMenuActive={menu.is_open() && active_menu_user.get() == Some(user)} onContextMenu={open_menu} />
                {(index + 1 < count).then(|| jsx! { <div className={styles::divider} data-flx="guild.guild-tabs.guild-bans-tab.divider" /> })}
            </Fragment>
        }
    }).collect();
    jsx! {
        <div className={styles::container} data-flx="guild.guild-tabs.guild-bans-tab.container">
            <div className={styles::header} data-flx="guild.guild-tabs.guild-bans-tab.header">
                <h2 className={styles::title} data-flx="guild.guild-tabs.guild-bans-tab.title">{said(tr!("Banned users"))}</h2>
                <p className={styles::subtitle} data-flx="guild.guild-tabs.guild-bans-tab.subtitle">{said(tr!("View and manage banned users."))}</p>
            </div>
            <div className={styles::controls} data-flx="guild.guild-tabs.guild-bans-tab.controls">
                <Input type="text" placeholder={tr!("Search bans")} value={&query} onChange={move |event: AnyEvent| search_query.set(event.value().into())}
                    leftIcon={jsx! { <MagnifyingGlassIcon size={rem_from_px(16.0)} weight={Weight::Bold} data-flx="guild.guild-tabs.guild-bans-tab.magnifying-glass-icon" /> }}
                    className={styles::searchInput} data-flx="guild.guild-tabs.guild-bans-tab.search-input.set-search-query.text" />
            </div>
            {(!has_bans).then(|| jsx! {
                <StatusSlate icon={ProhibitIcon::ICON} title={said(tr!("No banned users"))}
                    description={said(tr!("No users are currently banned from this community."))} fullHeight />
            })}
            {(count == 0 && has_bans && !query.is_empty()).then(|| jsx! {
                <div className={styles::notice} data-flx="guild.guild-tabs.guild-bans-tab.notice">
                    <p className={styles::noticeText} data-flx="guild.guild-tabs.guild-bans-tab.notice-text">
                        {said(tr!("No bans found matching your search."))}
                    </p>
                </div>
            })}
            {(count > 0).then(|| jsx! {
                <div className={styles::scrollContainer} data-flx="guild.guild-tabs.guild-bans-tab.scroll-container">
                    <div data-flx="guild.guild-tabs.guild-bans-tab.div">
                        <div className={styles::memberList} data-flx="guild.guild-tabs.guild-bans-tab.member-list">
                            <div className={styles::memberGroup} data-flx="guild.guild-tabs.guild-bans-tab.member-group">{items}</div>
                        </div>
                    </div>
                </div>
            })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_best_first() {
        assert_eq!(rank("Alex", "alex"), Some(0));
        assert_eq!(rank("Alexander", "alex"), Some(1));
        assert_eq!(rank("Old alex", "alex"), Some(2));
        assert_eq!(rank("palex", "alex"), Some(3));
        assert_eq!(rank("Bob", "alex"), None);
    }
}
