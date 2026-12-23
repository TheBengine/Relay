// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/user_profile_modal/ProfileBody.tsx, ProfileContent.tsx and
// UserProfileModalUserInfo.tsx

use super::mutual_item::*;
use super::user_note_editor::UserNoteEditor;
use super::user_profile_modal::UserProfileModal;
use crate::card::surface_state::use_autoplay_expanded_profile_animations;
use crate::card::user_profile_badges::UserProfileBadges;
use crate::card::user_profile_shared::*;
use crate::card::voice_activity_section::VoiceActivitySection;
use crate::menus::{GuildMemberContextMenu, UserContextMenu};
use crate::status::custom_status_display::CustomStatusDisplay;
use base::{tr, Id, Permissions};
use css::UserProfileModal as styles;
use icons::UsersThreeIcon;
use shared::avatar::StatusAwareAvatar;
use shared::controls::group_dm_avatar;
use shared::guild_icon::GuildIcon;
use shared::user_tag::UserTag;
use state::channel::channel_utils::get_dm_display_name;
use state::messaging::channel_textarea_focus_utils::focus_channel_textarea_after_navigation;
use state::navigation::navigation_commands;
use state::permissions::permission::On;
use state::slots::{self, MenuFor};
use state::user::nickname_utils::{format_tag_for_streamer_mode, get_nickname, NameScope};
use state::user::profile::Profile;
use state::user::profile_edit_access::can_edit_own_profile_badges;
use state::user::profile_guild_membership::{get_profile_membership_display_name, resolve_profile_guild_membership};
use state::{permission, selected_channel, user_note, users, Channel, Guild, User};
use std::cell::RefCell;
use std::rc::Rc;
use ui::commands::context_menu_commands;
use ui::commands::modal_commands::{self, modal};
use ui::tabs::{TabItem, Tabs};
use ui::Trans;
use ui_base::scroller::Scroller;
use view::prelude::*;
use view::web::HtmlTextAreaElement;

const MIN_TABS_SCALE: f64 = 0.7;
const TABS_SCALE_EPSILON: f64 = 0.001;
const TABS_FIT_PADDING: f64 = 1.0;

fn elements_in(parent: &web::Element) -> Vec<web::Element> {
    let children = parent.children();
    (0..children.length()).filter_map(|index| children.item(index)).collect()
}

/// How wide the tabs are at their full size on one line: measured on a copy nobody sees.
fn measure_unwrapped_tablist_width(tablist: &web::Element) -> Option<f64> {
    let copy: HtmlElement = tablist.clone_node_with_deep(true).ok()?.dyn_into().ok()?;
    let _ = copy.set_attribute("aria-hidden", "true");
    let look = [
        ("position", "absolute"), ("visibility", "hidden"), ("pointer-events", "none"), ("inset-block-start", "0"),
        ("inset-inline-start", "0"), ("z-index", "-1"), ("width", "max-content"), ("min-width", "max-content"),
        ("flex-wrap", "nowrap"), ("--tabs-scale", "1"),
    ];
    for (name, value) in look {
        let _ = copy.style().set_property(name, value);
    }
    view::dom::document().body()?.append_child(&copy).ok()?;
    let width = elements_in(&copy).iter().map(|tab| tab.get_bounding_client_rect().width()).sum();
    copy.remove();
    Some(width)
}

/// Makes the tabs smaller until they fit, and lets them take two lines when that is not enough.
fn fit_tabs(wrapper: &HtmlElement) -> Option<()> {
    let tablist = wrapper.query_selector("[role=\"tablist\"]").ok()??;
    let available = f64::from(wrapper.client_width()) - TABS_FIT_PADDING;
    if available <= 0.0 {
        return None;
    }
    let current = view::dom::window().get_computed_style(wrapper).ok()??.get_property_value("--tabs-scale").ok()?;
    let current = current.trim().parse::<f64>().ok().filter(|scale| *scale > 0.0).unwrap_or(1.0);
    let natural = measure_unwrapped_tablist_width(&tablist).filter(|width| *width > 0.0)?;
    let wraps = natural * MIN_TABS_SCALE > available;
    if wraps {
        let _ = wrapper.set_attribute("data-tabs-wrapped", "true");
    } else {
        let _ = wrapper.remove_attribute("data-tabs-wrapped");
    }
    let next = if wraps { MIN_TABS_SCALE } else { (available / natural).clamp(MIN_TABS_SCALE, 1.0) };
    if (current - next).abs() >= TABS_SCALE_EPSILON {
        let _ = wrapper.style().set_property("--tabs-scale", &format!("{next:.4}"));
    }
    Some(())
}

fn use_fitting_tabs(wrapper: Ref<Option<HtmlElement>>, labels: Vec<Str>) {
    use_layout_effect(labels, move || {
        let element = wrapper.get()?;
        fit_tabs(&element);
        let tabs = element.query_selector("[role=\"tablist\"]").ok().flatten().map(|list| elements_in(&list)).unwrap_or_default();
        let mut watched: Vec<&web::Element> = vec![&element];
        watched.extend(&tabs);
        let waiting = RefCell::new(None::<Frame>);
        Some(ResizeWatch::new(&watched, with!((element) move |_| {
            let element = element.clone();
            *waiting.borrow_mut() = Some(Frame::next(move |_| {
                fit_tabs(&element);
            }));
        })))
    });
}

#[component]
fn UserInfo(user: Rc<User>, profile: Rc<Profile>, show_profile_data_warning: bool) -> Node {
    let flx = |part: &str| format!("user.user-profile-modal.user-info.{part}");
    let always_animate = use_autoplay_expanded_profile_animations();
    let membership = resolve_profile_guild_membership(Some(&profile), None, None, false);
    let display_name = get_profile_membership_display_name(&user, &membership, profile.guild_id);
    let pronouns = profile.get_effective_profile().pronouns.filter(|pronouns| !pronouns.is_empty());
    let edit_badges = can_edit_own_profile_badges(user.id, Some(&profile)).then(|| Callback::new(|()| {
        modal_commands::pop();
        slots::OPEN_USER_SETTINGS_SECTION.call(("my_profile", "profile-badges".into()));
    }));
    jsx! {
        <div className={styles::userInfo} data-flx={flx("div")}>
            <div className={cx![styles::userInfoHeader, styles::userInfoHeaderDesktop]} data-flx={flx("div--2")}>
                <div className={styles::userInfoContent} data-flx={flx("div--3")}>
                    {show_profile_data_warning.then(|| jsx! {
                        <div className={styles::profileDataWarning} data-flx={flx("div--4")}><UserProfileDataWarning /></div>
                    })}
                    {profile.profile_limited.then(|| jsx! {
                        <div className={styles::profileDataWarning} data-flx={flx("profile-limited-notice")}><LimitedProfileNotice /></div>
                    })}
                    <div className={styles::nameRow} data-flx={flx("div--5")}>
                        <span className={styles::userName} data-flx={flx("span")}>{display_name}</span>
                        {user.bot.then(|| jsx! { <UserTag className={styles::userTag} system={user.system} large /> })}
                    </div>
                    <div className={styles::tagBadgeRow} data-flx={flx("div--6")}>
                        <div className={styles::usernameRow} data-flx={flx("div--7")}>{format_tag_for_streamer_mode(&user.tag())}</div>
                        <div className={styles::badgesWrapper} data-flx={flx("div--8")}>
                            <UserProfileBadges badges={profile.profile_badges.clone()} isModal onEditBadges={edit_badges}
                                data-flx={flx("user-profile-badges")} />
                        </div>
                    </div>
                    {pronouns.map(|pronouns| jsx! {
                        <div className={styles::pronouns} data-flx={flx("div--9")}>
                            <span className={styles::srOnly} data-flx={flx("span--2")}><Trans>"Pronouns: "</Trans></span>
                            {pronouns}
                        </div>
                    })}
                    <div className={styles::customStatusRow} data-flx={flx("div--10")}>
                        <CustomStatusDisplay userId={user.id} className={styles::customStatusText} allowJumboEmoji maxLines={0}
                            alwaysAnimate={always_animate} />
                    </div>
                </div>
            </div>
        </div>
    }
}

#[component]
fn ProfileContent(profile: Rc<Profile>, user: Rc<User>, auto_focus_note: bool, note_ref: Ref<Option<HtmlTextAreaElement>>) -> Node {
    let membership = resolve_profile_guild_membership(Some(&profile), None, None, false);
    let guild = profile.guild();
    let can_manage_roles = guild.is_some_and(|guild| permission().can(Permissions::MANAGE_ROLES, On::Guild(guild.id)));
    jsx! {
        <div className={styles::profileContent} data-flx="user.user-profile-modal.profile-content.div">
            <div className={styles::profileContentHeader} data-flx="user.user-profile-modal.profile-content.div--2">
                <VoiceActivitySection userId={user.id} onNavigate={|| modal_commands::pop()} showAllActivities />
                <UserProfileBio profile={&profile} />
                <UserProfileTimezoneInfo profile={&profile} />
                <UserProfileRoles profile={profile} userId={user.id} memberRoles={membership.roles().to_vec()} canManageRoles={can_manage_roles} />
                <UserNoteEditor userId={user.id} initialNote={user_note().get_user_note(user.id)} autoFocus={auto_focus_note} noteRef={note_ref} />
            </div>
        </div>
    }
}

fn empty_state(list: &str, text: Node) -> Node {
    let flx = |part: &str| format!("user.user-profile-modal.render-mutual-{list}-list.{part}");
    jsx! {
        <div className={styles::emptyState} data-flx={flx("div--2")}>
            <UsersThreeIcon className={styles::emptyStateIcon} data-flx={flx("users-three-icon")} />
            {text}
        </div>
    }
}

fn mutual_friends_list(friends: Vec<Rc<User>>, guild_id: Option<Id>) -> Node {
    let rows = friends.iter().map(|friend| {
        let friend_id = friend.id;
        let look_at = move || {
            if let Some(key) = modal_commands::top_modal_key() {
                modal_commands::update(&key, move |_| modal(move || jsx! { <UserProfileModal userId={friend_id} guildId={guild_id} /> }));
            }
        };
        let friend_of_menu = friend.clone();
        let menu = with!((friend_of_menu) move |event: MouseEvent| {
            let friend = friend_of_menu.clone();
            let menu = with!((friend) move |on_close: Callback| match guild_id {
                Some(guild_id) => jsx! { <GuildMemberContextMenu user={friend.clone()} guildId={guild_id} onClose={on_close} /> },
                None => jsx! { <UserContextMenu user={friend.clone()} onClose={on_close} /> },
            });
            context_menu_commands::open_from_event(&event, menu, Default::default());
        });
        let tag = format_tag_for_streamer_mode(&friend.tag());
        jsx! {
            <MutualItem key={friend_id} kind="friend" picture={jsx! { <StatusAwareAvatar size={40} user={friend.clone()} /> }}
                name={get_nickname(friend, guild_id.map_or(NameScope::NoGuild, NameScope::Guild), None)} line={jsx! { <>{tag}</> }}
                onClick={look_at} onContextMenu={menu} />
        }
    });
    let rows: Vec<Node> = rows.collect();
    jsx! {
        <div className={styles::mutualFriendsList} data-flx="user.user-profile-modal.render-mutual-friends-list.div">
            {rows}
            {friends.is_empty().then(|| empty_state("friends", jsx! { <Trans>"No mutual friends found."</Trans> }))}
        </div>
    }
}

fn group_row(group: Rc<Channel>) -> Node {
    let id = group.id;
    let open = move || {
        modal_commands::pop();
        navigation_commands::select_channel(None, Some(id), None, Default::default());
        focus_channel_textarea_after_navigation(id);
    };
    let menu = with!((group) move |event: MouseEvent| {
        let menu = with!((group) move |on_close: Callback| {
            slots::GROUP_DM_CONTEXT_MENU.call(MenuFor { about: group.clone(), on_close })
        });
        context_menu_commands::open_from_event(&event, menu, Default::default());
    });
    let members = tr!("{count, plural, one {# member} other {# members}}", count = group.recipient_ids.len() + 1);
    jsx! {
        <MutualItem key={id} kind="group" picture={group_dm_avatar(&group, 40)} name={get_dm_display_name(&group)} line={jsx! { <>{members}</> }}
            onClick={open} onContextMenu={menu} />
    }
}

fn community_row((guild, nick): (Rc<Guild>, Option<Str>)) -> Node {
    let id = guild.id;
    let open = move || {
        modal_commands::pop();
        let channel = untracked(|| selected_channel().selected_channel_ids().get(&id));
        navigation_commands::select_guild(id, channel, Default::default());
    };
    let menu = with!((guild) move |event: MouseEvent| {
        let menu = with!((guild) move |on_close: Callback| slots::GUILD_CONTEXT_MENU.call(MenuFor { about: guild.clone(), on_close }));
        context_menu_commands::open_from_event(&event, menu, Default::default());
    });
    let picture = jsx! {
        <GuildIcon id={id} name={&guild.name} icon={guild.icon.clone()} className={styles::mutualGuildIcon} sizePx={40.0}
            data-flx="user.user-profile-modal.mutual-guild-item.guild-icon" />
    };
    let nick = nick.filter(|nick| !nick.is_empty()).map_or(Node::Empty, |nick| jsx! {
        <>
            <span className={styles::srOnly} data-flx="user.user-profile-modal.mutual-guild-item.span--3"><Trans>"Nickname: "</Trans></span>
            {nick}
        </>
    });
    jsx! { <MutualItem key={id} kind="guild" picture={picture} name={&guild.name} line={nick} onClick={open} onContextMenu={menu} /> }
}

fn mutual_places_list(groups: Vec<Rc<Channel>>, communities: Vec<(Rc<Guild>, Option<Str>)>) -> Node {
    let divider = !groups.is_empty() && !communities.is_empty();
    let is_empty = groups.is_empty() && communities.is_empty();
    jsx! {
        <div className={styles::mutualFriendsList} data-flx="user.user-profile-modal.render-mutual-communities-groups-list.div">
            {groups.into_iter().map(group_row).collect::<Vec<_>>()}
            {divider.then(|| jsx! {
                <div className={styles::mutualSectionDivider}
                    data-flx="user.user-profile-modal.render-mutual-communities-groups-list.section-divider" />
            })}
            {communities.into_iter().map(community_row).collect::<Vec<_>>()}
            {is_empty.then(|| empty_state("communities-groups", jsx! { <>{tr!("No mutual communities found.")}</> }))}
        </div>
    }
}

const OVERVIEW: &str = "overview";
const MUTUAL_FRIENDS: &str = "mutual_friends";
const MUTUAL_PLACES: &str = "mutual_communities_groups";

#[component]
pub fn ProfileBody(
    profile: Rc<Profile>,
    user: Rc<User>,
    auto_focus_note: bool,
    note_ref: Ref<Option<HtmlTextAreaElement>>,
    show_profile_data_warning: bool,
) -> Node {
    let active_tab = use_state(|| Str::Static(OVERVIEW));
    let friends: Vec<Rc<User>> = profile.mutual_friends.iter().flat_map(|friends| friends.iter()).map(|friend| Rc::new(User::new(friend))).collect();
    let groups = get_mutual_group_channels(user.id);
    let communities = get_mutual_communities(profile.mutual_guilds.as_deref().unwrap_or_default());
    let mut tabs = vec![(OVERVIEW, tr!("Overview"))];
    if !user.bot {
        tabs.push((MUTUAL_FRIENDS, tr!("Mutual friends ({count})", count = friends.len())));
    }
    tabs.push((MUTUAL_PLACES, mutual_items_label(communities.len(), groups.len())));
    let wrapper = use_ref(|| None::<HtmlElement>);
    use_fitting_tabs(wrapper, tabs.iter().map(|(_, label)| label.clone()).collect());
    let is_current_user = users().current_user_id() == Some(user.id);
    let shown = active_tab.get();
    let content = match shown.as_str() {
        MUTUAL_FRIENDS if !user.bot => mutual_friends_list(friends, profile.guild_id),
        OVERVIEW => jsx! { <ProfileContent profile={&profile} user={&user} autoFocusNote={auto_focus_note} noteRef={note_ref} /> },
        _ => mutual_places_list(groups, communities),
    };
    let tabs = tabs.into_iter().map(|(key, label)| TabItem { key: key.into(), label: jsx! { <>{label}</> } }).collect::<Vec<_>>();
    jsx! {
        <div className={styles::contentContainer} data-flx="user.user-profile-modal.profile-body.div">
            <UserInfo user={&user} profile={&profile} showProfileDataWarning={show_profile_data_warning} />
            {if is_current_user {
                jsx! { <div className={styles::separator} data-flx="user.user-profile-modal.profile-body.div--3" /> }
            } else {
                jsx! {
                    <div ref={wrapper} className={styles::tabsWrapper} data-flx="user.user-profile-modal.profile-body.div--2">
                        <Tabs activeTab={shown} onTabChange={move |tab: Str| active_tab.set(tab)} tabs={tabs} />
                    </div>
                }
            }}
            <div className={styles::profileContentWrapper} data-flx="user.user-profile-modal.profile-body.div--4">
                <Scroller key="user-profile-modal-content-scroller" className={styles::scrollerFullHeight}
                    data-flx="user.user-profile-modal.profile-body.scroller">
                    {content}
                </Scroller>
            </div>
        </div>
    }
}
