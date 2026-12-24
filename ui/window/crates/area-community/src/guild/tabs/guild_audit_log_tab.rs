// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/{GuildAuditLogTab,GuildAuditLogTabUtils}.tsx

//! Who did what in the community. Lines do not open: see `guild_audit_log_sentence.rs`.

use super::guild_audit_log_sentence::{get_action_kind, get_target_type, ActionKind, GuildAuditLogSentence, Target};
use base::constants::audit_log_action_type::audit_log_action_type as actions;
use base::constants::channel_constants::channel_types;
use base::{texts, tr, Id};
use css::GuildAuditLogTab as styles;
use icons::*;
use shared::avatars::Avatar;
use state::app::audit_log_constants::{get_translated_audit_log_actions, THREAD_AUDIT_LOG_ACTIONS};
use state::guild::guild_commands::{self, GuildAuditLogEntryResponse};
use state::threads::thread_commands::ingest_search_threads;
use state::threads::thread_guilds::thread_guilds;
use state::user::date_formatting::get_formatted_date_time;
use state::user::nickname_utils;
use state::{guild_members, slots, users};
use std::collections::HashSet;
use ui::combobox::{Combobox, ComboboxOption};
use ui::components::spinner::{Spinner, SpinnerSize};
use ui::dialogs::shared::{StatusAction, StatusSlate};
use ui::ButtonVariant;
use ui_base::theme::rem_from_px;
use ui_base::utils::shared_observers::{observe_intersection, ObserverOptions};
use view::prelude::*;

const LOG_PAGE_SIZE: u32 = 50;
const USER_FILTER_AVATAR_SIZE: u32 = 28;
const INFINITE_SCROLL_OVERSCAN_PX: u32 = 1200;

fn went_wrong() -> Str {
    tr!("Something went wrong while loading the activity log.")
}

/// `None`: the channel's own sign.
fn icon_of(action: u32) -> Option<IconRef> {
    Some(match get_target_type(action) {
        Target::Guild => GearIcon::ICON,
        Target::User => UserGearIcon::ICON,
        Target::Channel => return None,
        Target::Role => TagIcon::ICON,
        Target::Invite => LinkIcon::ICON,
        Target::Webhook => PlugIcon::ICON,
        Target::Emoji => SmileyIcon::ICON,
        Target::Sticker => StampIcon::ICON,
        Target::Message if matches!(action, actions::MESSAGE_DELETE | actions::MESSAGE_BULK_DELETE) => TrashIcon::ICON,
        Target::Message => PencilSimpleIcon::ICON,
        Target::All => BuildingsIcon::ICON,
    })
}

fn action_icon(action: u32, size: f64, class_name: &'static str, data_flx: &'static str) -> Node {
    if let Some(icon) = icon_of(action) {
        return jsx! { <Icon icon={icon} size={rem_from_px(size)} weight={Weight::Bold} className={(!class_name.is_empty()).then_some(Str::from(class_name))} data-flx={data_flx} /> };
    }
    let kind = match action {
        actions::STAGE_INSTANCE_CREATE | actions::STAGE_INSTANCE_UPDATE | actions::STAGE_INSTANCE_DELETE => channel_types::GUILD_STAGE_VOICE,
        actions::THREAD_CREATE | actions::THREAD_UPDATE | actions::THREAD_DELETE => channel_types::PUBLIC_THREAD,
        _ => channel_types::GUILD_TEXT,
    };
    slots::CHANNEL_ICON.call(slots::ChannelIcon {
        channel: None,
        kind,
        class_name: class_name.into(),
        data_flx: "guild.guild-tabs.guild-audit-log-tab.channel-type-glyph.channel-icon".into(),
        size: Some(rem_from_px(size)),
    })
}

fn render_user_option(option: &ComboboxOption, guild_id: Id) -> Node {
    let Some(user) = option.value.as_deref().and_then(Id::parse) else {
        return jsx! {
            <div className={styles::userSelectRowGlobal} data-flx="guild.guild-tabs.guild-audit-log-tab.render-content.user-select-row-global">
                <span className={styles::userSelectLabel} data-flx="guild.guild-tabs.guild-audit-log-tab.render-content.user-select-label">
                    {&option.label}
                </span>
            </div>
        };
    };
    jsx! {
        <div className={styles::userSelectRow} data-flx="guild.guild-tabs.guild-audit-log-tab.render-content.user-select-row">
            {users().get_user(user).map(|user| jsx! {
                <div className={styles::userSelectAvatarWrapper}
                    data-flx="guild.guild-tabs.guild-audit-log-tab.render-content.user-select-avatar-wrapper">
                    <Avatar user={user} size={USER_FILTER_AVATAR_SIZE} guildId={guild_id}
                        data-flx="guild.guild-tabs.guild-audit-log-tab.render-content.avatar" />
                </div>
            })}
            <span className={styles::userSelectLabel} data-flx="guild.guild-tabs.guild-audit-log-tab.render-content.user-select-label--2">
                {&option.label}
            </span>
        </div>
    }
}

fn render_action_option(option: &ComboboxOption) -> Node {
    const ICON: &str = "guild.guild-tabs.guild-audit-log-tab.render-content.icon";
    let action = option.value.as_deref().and_then(|value| value.parse::<u32>().ok());
    let (icon, tone) = match action {
        Some(action) => {
            let tone = match get_action_kind(action) {
                ActionKind::Create => styles::actionSelectIconCreate,
                ActionKind::Update => styles::actionSelectIconUpdate,
                ActionKind::Delete => styles::actionSelectIconDelete,
            };
            (action_icon(action, 18.0, "", ICON), tone)
        }
        None => {
            let icon = jsx! { <FunnelSimpleIcon size={rem_from_px(18.0)} weight={Weight::Bold} data-flx={ICON} /> };
            (icon, styles::actionSelectIconNeutral)
        }
    };
    jsx! {
        <div className={styles::actionSelectRow} data-flx="guild.guild-tabs.guild-audit-log-tab.render-content.action-select-row">
            <span className={cx![styles::actionSelectIcon, tone]} aria-hidden
                data-flx="guild.guild-tabs.guild-audit-log-tab.render-content.action-select-icon">{icon}</span>
            <span className={styles::actionSelectLabel} data-flx="guild.guild-tabs.guild-audit-log-tab.render-content.action-select-label">
                {&option.label}
            </span>
        </div>
    }
}

fn render_entry(entry: &GuildAuditLogEntryResponse, guild_id: Id) -> Node {
    let actor = entry.user_id.and_then(|id| users().get_user(id));
    jsx! {
        <div key={entry.id} className={styles::auditLog} data-flx="guild.guild-tabs.guild-audit-log-tab.div">
            <div className={cx![styles::header, styles::headerStatic, styles::headerDefault]} data-flx="guild.guild-tabs.guild-audit-log-tab.div--2">
                <span className={styles::icon} aria-hidden data-flx="guild.guild-tabs.guild-audit-log-tab.icon--2">
                    {action_icon(entry.action_type, 20.0, styles::iconGlyph, "guild.guild-tabs.guild-audit-log-tab.icon-glyph--2")}
                </span>
                <div className={styles::avatar} data-flx="guild.guild-tabs.guild-audit-log-tab.avatar--3">
                    {match actor {
                        Some(user) => jsx! { <Avatar user={user} size={32} guildId={guild_id} data-flx="guild.guild-tabs.guild-audit-log-tab.avatar--4" /> },
                        None => Node::Empty,
                    }}
                </div>
                <div className={styles::textBlock} data-flx="guild.guild-tabs.guild-audit-log-tab.text-block--2">
                    <div className={styles::titleRow} data-flx="guild.guild-tabs.guild-audit-log-tab.title-row--2">
                        <span className={styles::summary} data-flx="guild.guild-tabs.guild-audit-log-tab.summary--2">
                            <GuildAuditLogSentence entry={entry.clone()} guildId={guild_id} />
                        </span>
                    </div>
                    <div className={styles::metaRow} data-flx="guild.guild-tabs.guild-audit-log-tab.meta-row--2">
                        <span className={styles::timestamp} data-flx="guild.guild-tabs.guild-audit-log-tab.timestamp--2">
                            {get_formatted_date_time(entry.id.timestamp())}
                        </span>
                    </div>
                </div>
            </div>
        </div>
    }
}

/// Everybody in the community, by name.
fn build_user_options(guild_id: Id) -> Vec<ComboboxOption> {
    let mut people: Vec<(Str, Id)> =
        guild_members().get_members(guild_id).iter().map(|member| (nickname_utils::get_display_name(&member.user), member.user.id)).collect();
    people.sort_by(|a, b| base::time::compare(&a.0, &b.0, "", "{}"));
    people.into_iter().map(|(name, id)| ComboboxOption::new(id.to_string(), name)).collect()
}

#[component]
pub fn GuildAuditLogTab(guild_id: Id) -> Node {
    let entries = use_state(Vec::<GuildAuditLogEntryResponse>::new);
    let is_loading = use_state(|| false);
    let error = use_state(|| None::<Str>);
    let has_successful_empty_load = use_state(|| false);
    let selected_user = use_state(Str::default);
    let selected_action = use_state(Str::default);
    let has_more = use_state(|| true);

    let mut user_options = vec![ComboboxOption::new("", tr!("All users"))];
    user_options.extend(build_user_options(guild_id));
    let threads_active = thread_guilds().is_active(guild_id);
    let mut action_options = vec![ComboboxOption::new("", tr!("All actions"))];
    action_options.extend(get_translated_audit_log_actions(threads_active).iter().map(|action| ComboboxOption::new(action.value.to_string(), action.label)));
    use_effect((threads_active, selected_action.get()), move || {
        let is_of_threads = |chosen: &Str| THREAD_AUDIT_LOG_ACTIONS.iter().any(|action| action.value.to_string() == **chosen);
        if !threads_active && selected_action.with(is_of_threads) {
            selected_action.set(Str::default());
        }
    });

    let (user, action) = (selected_user.get(), selected_action.get());
    let load = use_callback((guild_id, user.clone(), action.clone()), with!((user, action) move |before: Option<Id>| {
        is_loading.set(true);
        error.set(None);
        let (user, action) = (Id::parse(&user), action.parse::<u32>().ok());
        view::spawn(async move {
            let reset = before.is_none();
            match guild_commands::fetch_guild_audit_logs(guild_id, user, action, Some(LOG_PAGE_SIZE), before).await {
                Ok(response) => {
                    let fetched = response.audit_log_entries;
                    users().cache_users(&response.users);
                    if !response.threads.is_empty() {
                        ingest_search_threads(&response.threads, &[]);
                    }
                    has_successful_empty_load.set(reset && fetched.is_empty());
                    has_more.set(fetched.len() == LOG_PAGE_SIZE as usize);
                    entries.update(|all| {
                        if reset {
                            all.clear();
                        }
                        all.extend(fetched);
                    });
                }
                Err(_) => {
                    error.set(Some(went_wrong()));
                    has_successful_empty_load.set(false);
                }
            }
            is_loading.set(false);
        });
    }));
    use_effect((guild_id, user, action), with!((load) move || load.call(None)));

    let shown = entries.get();
    let count = shown.len();
    use_effect((guild_id, count, shown.last().map(|entry| entry.id)), with!((shown) move || {
        let mut ids = HashSet::new();
        for entry in &shown {
            ids.extend(entry.user_id);
            if get_target_type(entry.action_type) == Target::User {
                ids.extend(entry.target_id.as_deref().and_then(Id::parse));
            }
        }
        if !ids.is_empty() {
            view::spawn(async move {
                let _ = guild_members().ensure_members_loaded(guild_id, &ids.into_iter().collect::<Vec<_>>()).await;
            });
        }
    }));
    let failed = error.get();
    let has_failed = failed.is_some();
    let loading = is_loading.get();
    let more = has_more.get() && count > 0 && !has_failed;
    let sentinel = use_ref(|| None::<web::Element>);
    use_effect((more, count, loading, load.clone()), with!((load) move || {
        let element = sentinel.get().filter(|_| more)?;
        let options = ObserverOptions { root: None, root_margin: format!("0px 0px {INFINITE_SCROLL_OVERSCAN_PX}px 0px").into(), threshold: vec![0.0] };
        Some(observe_intersection(&element, options, move |seen| {
            if seen.is_intersecting() && !loading {
                load.call(entries.with(|entries| entries.last().map(|entry| entry.id)));
            }
        }))
    }));
    let is_empty = !has_failed && !loading && count == 0 && has_successful_empty_load.get();
    let lines: Vec<Node> = shown.iter().map(|entry| render_entry(entry, guild_id)).collect();
    jsx! {
        <div className={styles::container} data-flx="guild.guild-tabs.guild-audit-log-tab.container">
            <div className={styles::headerTop} data-flx="guild.guild-tabs.guild-audit-log-tab.header-top">
                <h2 className={styles::pageTitle} data-flx="guild.guild-tabs.guild-audit-log-tab.page-title">{tr!("Activity log")}</h2>
                <p className={styles::pageSubtitle} data-flx="guild.guild-tabs.guild-audit-log-tab.page-subtitle">
                    {tr!("Track moderator actions across the community.")}
                </p>
            </div>
            <div className={styles::filterRow} data-flx="guild.guild-tabs.guild-audit-log-tab.filter-row">
                <Combobox value={Some(selected_user.get())} onChange={move |value: Option<Str>| selected_user.set(value.unwrap_or_default())}
                    options={user_options} placeholder={tr!("All users")} label={tr!("Filter by user")}
                    renderOption={move |(option, _): (ComboboxOption, bool)| render_user_option(&option, guild_id)}
                    renderValue={move |option: ComboboxOption| render_user_option(&option, guild_id)}
                    data-flx="guild.guild-tabs.guild-audit-log-tab.select" />
                <Combobox value={Some(selected_action.get())} onChange={move |value: Option<Str>| selected_action.set(value.unwrap_or_default())}
                    options={action_options} placeholder={tr!("All actions")} label={tr!("Filter by action")}
                    renderOption={|(option, _): (ComboboxOption, bool)| render_action_option(&option)}
                    renderValue={|option: ComboboxOption| render_action_option(&option)}
                    data-flx="guild.guild-tabs.guild-audit-log-tab.select--2" />
            </div>
            <div className={styles::entries} data-flx="guild.guild-tabs.guild-audit-log-tab.entries">
                {(loading && count == 0).then(|| jsx! {
                    <div className={styles::spinnerRow} data-flx="guild.guild-tabs.guild-audit-log-tab.spinner-row">
                        <Spinner size={SpinnerSize::Large} data-flx="guild.guild-tabs.guild-audit-log-tab.spinner" />
                    </div>
                })}
                {(count > 0 && !has_failed).then(|| jsx! {
                    <div className={styles::entryList} data-flx="guild.guild-tabs.guild-audit-log-tab.entry-list">{lines}</div>
                })}
                {is_empty.then(|| jsx! {
                    <div className={styles::emptyState} data-flx="guild.guild-tabs.guild-audit-log-tab.empty-state">
                        <StatusSlate icon={ClipboardTextIcon::ICON} title={tr!("No logs yet")}
                            description={tr!("Moderation actions and community changes will appear here.")} />
                    </div>
                })}
                {failed.filter(|_| !loading).map(|description| {
                    let retry = StatusAction { variant: ButtonVariant::Secondary, ..StatusAction::new(texts::TRY_AGAIN, with!((load) move || load.call(None))) };
                    jsx! {
                        <div className={styles::errorState} data-flx="guild.guild-tabs.guild-audit-log-tab.error-state">
                            <StatusSlate icon={WarningCircleIcon::ICON} title={tr!("Unable to load activity logs")} description={description} actions={vec![retry]} />
                        </div>
                    }
                })}
                {more.then(|| jsx! {
                    <div className={styles::loadMore} data-flx="guild.guild-tabs.guild-audit-log-tab.load-more">
                        <div ref={sentinel} aria-hidden style={style! { "height" => "1px", "width" => "100%" }} data-flx="guild.guild-tabs.guild-audit-log-tab.div--3" />
                        {loading.then(|| jsx! { <Spinner data-flx="guild.guild-tabs.guild-audit-log-tab.spinner--2" /> })}
                    </div>
                })}
            </div>
        </div>
    }
}
