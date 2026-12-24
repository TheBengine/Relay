// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/BlockedUsersTab.tsx

use super::said;
use state::slots::{ChangeRelationship, RelationshipChange, CHANGE_RELATIONSHIP};
use base::constants::user_constants::relationship_types;
use base::{texts, tr, Id};
use css::BlockedUsersTab as styles;
use icons::{CopyIcon, DotsThreeVerticalIcon, ProhibitIcon, UserIcon, Weight};
use shared::avatars::StatusAwareAvatar;
use state::user::nickname_utils::{format_user_tag_for_streamer_mode, get_nickname, NameScope};
use state::user::user_profile_commands::open_user_profile;
use state::{relationships, users, User};
use std::rc::Rc;
use ui::action_menu::{MenuGroup, MenuItem};
use ui::commands::context_menu_commands;
use ui::commands::text_copy_commands;
use ui::dialogs::shared::StatusSlate;
use ui::utils::compare_strings::compare_strings;
use ui::{Button, ButtonVariant};
use ui_base::theme::rem_from_px;
use view::prelude::*;

fn view_profile(user_id: Id) {
    open_user_profile(user_id, None, false);
}

fn open_more_options(user: &User, event: &MouseEvent) {
    let (user_id, tag) = (user.id, user.tag());
    let menu = move |on_close: Callback| {
        let tag = tag.clone();
        let close = on_close.clone();
        jsx! {
            <>
                <MenuGroup data-flx="user.blocked-users-tab.handle-more-options-click.menu-group">
                    <MenuItem icon={jsx! { <UserIcon size={rem_from_px(16.0)} data-flx="user.blocked-users-tab.handle-more-options-click.user-icon" /> }}
                        onClick={move || { close.run(); view_profile(user_id); }}
                        data-flx="user.blocked-users-tab.handle-more-options-click.menu-item.close">
                        {texts::VIEW_PROFILE}
                    </MenuItem>
                </MenuGroup>
                <MenuGroup data-flx="user.blocked-users-tab.handle-more-options-click.menu-group--2">
                    <MenuItem icon={jsx! { <CopyIcon size={rem_from_px(16.0)} data-flx="user.blocked-users-tab.handle-more-options-click.copy-icon" /> }}
                        onClick={move || {
                            on_close.run();
                            let tag = tag.clone();
                            view::spawn(async move { let _ = text_copy_commands::copy(&tag, true).await; });
                        }}
                        data-flx="user.blocked-users-tab.handle-more-options-click.menu-item.close--2">
                        {texts::COPY_USERNAME}
                    </MenuItem>
                </MenuGroup>
            </>
        }
    };
    context_menu_commands::open_from_event(event, menu, Default::default());
}

#[component]
fn UserCard(user: Rc<User>) -> Node {
    let user_id = user.id;
    let display_name = get_nickname(&user, NameScope::NoGuild, None);
    let view_label = tr!("View {userName}'s profile", userName = display_name.clone());
    jsx! {
        <div className={styles::userCard} data-flx="user.blocked-users-tab.user-card">
            <div className={styles::userInfo} data-flx="user.blocked-users-tab.user-info">
                <button type="button" className={styles::avatarButton} onClick={move || view_profile(user_id)} aria-label={view_label.clone()}
                    data-flx="user.blocked-users-tab.avatar-button.view-profile">
                    <StatusAwareAvatar user={user.clone()} size={32} disablePresence />
                </button>
                <button type="button" className={styles::usernameButton} onClick={move || view_profile(user_id)} aria-label={view_label}
                    data-flx="user.blocked-users-tab.username-button.view-profile">
                    <div className={styles::usernameContainer} data-flx="user.blocked-users-tab.username-container">
                        <span className={styles::username} data-flx="user.blocked-users-tab.username">{display_name.clone()}</span>
                        <span className={styles::discriminator} data-flx="user.blocked-users-tab.discriminator">
                            {format_user_tag_for_streamer_mode(&user)}
                        </span>
                    </div>
                </button>
            </div>
            <div className={styles::actions} data-flx="user.blocked-users-tab.actions">
                <Button variant={ButtonVariant::Secondary} small
                    onClick={move |e: MouseEvent| {
                        let change = RelationshipChange::Unblock;
                        CHANGE_RELATIONSHIP.call(ChangeRelationship { user: user_id, change, bypass_confirm: e.shift_key() });
                    }}
                    data-flx="user.blocked-users-tab.button.unblock-user">
                    {said("Unblock")}
                </Button>
                <Button variant={ButtonVariant::Secondary} small square
                    icon={jsx! { <DotsThreeVerticalIcon weight={Weight::Bold} className={styles::moreIcon} data-flx="user.blocked-users-tab.more-icon" /> }}
                    aria-label={tr!("More actions for {displayName}", displayName = display_name)}
                    onClick={move |e: MouseEvent| open_more_options(&user, &e)}
                    data-flx="user.blocked-users-tab.button.more-options-click" />
            </div>
        </div>
    }
}

#[component]
pub fn BlockedUsersContent() -> Node {
    let blocked = relationships().get_relationships().into_iter().filter(|relationship| relationship.kind == relationship_types::BLOCKED);
    let mut blocked: Vec<Rc<User>> = blocked.filter_map(|relationship| users().get_user(relationship.id)).collect();
    blocked.sort_by_cached_key(|user| ByName(get_nickname(user, NameScope::NoGuild, None)));
    if blocked.is_empty() {
        return jsx! {
            <StatusSlate icon={ProhibitIcon::ICON} title={said("No blocked users")} description={said("You haven't blocked anyone yet.")} />
        };
    }
    jsx! {
        <div className={styles::userList} data-flx="user.blocked-users-tab.user-list">
            {blocked.into_iter().map(|user| jsx! { <UserCard key={user.id} user={&user} /> }).collect::<Vec<_>>()}
        </div>
    }
}

/// Sorts as `localeCompare` does.
#[derive(PartialEq, Eq)]
struct ByName(Str);
impl Ord for ByName {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        compare_strings(&self.0, &other.0)
    }
}
impl PartialOrd for ByName {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
