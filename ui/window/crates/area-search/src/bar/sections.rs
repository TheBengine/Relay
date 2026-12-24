// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/message_search_bar/: ChannelsSection.tsx, DateSection.tsx,
// FilterOption.tsx, HistorySection.tsx, PlaintextSection.tsx, UsersSection.tsx, ValuesSection.tsx

use super::autocomplete_option::Rows;
use super::suggestions::{resolve_channel_suggestion_display_name, AutocompleteType, Suggestion};
use crate::rules::search_filter_options::SearchFilterOption;
use crate::rules::search_privacy_utils::format_entry_for_streamer_mode;
use base::{tr, Id};
use css::MessageSearchBar as styles;
use icons::{ClockIcon, FunnelIcon, Icon, IconRef, MagnifyingGlassIcon, TrashIcon, Weight};
use shared::avatars::StatusAwareAvatar;
use state::user::nickname_utils::{format_user_tag_for_streamer_mode, get_nickname};
use state::{slots, Channel, User};
use std::rc::Rc;
use ui_base::theme::rem_from_px;
use view::prelude::*;
use view::IntoNode;

/// `flx`: what stands between the names of the area and of the part in `data-flx`; `nth`: what a second one has behind it.
struct Section {
    flx: &'static str,
    nth: &'static str,
    icon: (IconRef, &'static str, u32),
    title: Node,
    beside: Node,
}
impl Section {
    fn new(flx: &'static str, icon: (IconRef, &'static str, u32), title: impl IntoNode) -> Self {
        Self { flx, nth: "", icon, title: title.into_node(), beside: Node::Empty }
    }
    fn around(self, key: Str, rows: Vec<Node>) -> Node {
        let Section { flx, nth, icon: (icon, icon_flx, size), title, beside } = self;
        let name = |part: &str, nth: &str| Str::from(format!("channel.message-search-bar.{flx}.{part}{nth}"));
        jsx! {
            <div key={key} className={styles::popoutSection} data-flx={name("popout-section", nth)}>
                <div className={styles::popoutSectionHeader} data-flx={name("popout-section-header", nth)}>
                    <span className={cx![styles::flex, styles::itemsCenter, styles::gap2]} data-flx={name("flex", nth)}>
                        <Icon icon={icon} weight={Weight::Regular} size={rem_from_px(f64::from(size))} data-flx={name(icon_flx, "")} />
                        {title}
                    </span>
                    {beside}
                </div>
                {rows}
            </div>
        }
    }
}

const FUNNEL: &str = "funnel-icon";
const GLASS: &str = "magnifying-glass-icon";

fn filter_row(rows: &Rows, index: usize, option: &SearchFilterOption) -> Node {
    rows.option(option.key.to_owned(), index, jsx! {
        <div className={styles::optionLabel} data-flx="channel.message-search-bar.filter-option.option-label">
            <div className={styles::optionContent} data-flx="channel.message-search-bar.filter-option.option-content">
                <div className={styles::optionText} data-flx="channel.message-search-bar.filter-option.option-text">
                    <span className={styles::optionTitle} data-flx="channel.message-search-bar.filter-option.option-title">
                        <span className={styles::searchFilter} data-flx="channel.message-search-bar.filter-option.search-filter">
                            {option.syntax}
                        </span>
                        <span className={styles::optionDescription}
                            data-flx="channel.message-search-bar.filter-option.option-description">
                            {option.description.clone()}
                        </span>
                    </span>
                </div>
            </div>
        </div>
    })
}

/// Label and content around what a row shows.
fn labelled(flx: &str, content_class: Option<&'static str>, children: Node) -> Node {
    jsx! {
        <div className={styles::optionLabel} data-flx={format!("channel.message-search-bar.{flx}.option-label")}>
            <div className={cx![styles::optionContent, content_class.unwrap_or_default()]}
                data-flx={format!("channel.message-search-bar.{flx}.option-content")}>
                {children}
            </div>
        </div>
    }
}

fn channel_row(flx: &str, channel: &Channel, name: Str, is_span: bool) -> Node {
    let row_flx = format!("channel.message-search-bar.{flx}.channel-row");
    let icon = slots::CHANNEL_ICON.call(slots::ChannelIcon {
        channel: Some(channel.id),
        kind: channel.kind,
        class_name: styles::channelIcon.into(),
        data_flx: format!("channel.message-search-bar.{flx}.channel-icon").into(),
        size: None,
    });
    let name = jsx! {
        <span className={styles::channelName} data-flx={format!("channel.message-search-bar.{flx}.channel-name")}>{name}</span>
    };
    if is_span {
        jsx! { <span className={styles::channelRow} data-flx={row_flx}>{icon}{name}</span> }
    } else {
        jsx! { <div className={styles::channelRow} data-flx={row_flx}>{icon}{name}</div> }
    }
}

fn user_row(user: &Rc<User>, guild_id: Option<Id>) -> Node {
    labelled("users-section", None, jsx! {
        <div className={styles::optionText} data-flx="channel.message-search-bar.users-section.option-text">
            <div className={styles::optionTitle} data-flx="channel.message-search-bar.users-section.option-title">
                <span className={cx![styles::userRow, styles::gap1]} data-flx="channel.message-search-bar.users-section.user-row">
                    <span className={cx![styles::userRow, styles::gap2]}
                        data-flx="channel.message-search-bar.users-section.user-row--2">
                        <StatusAwareAvatar user={user.clone()} size={16}
                            data-flx="channel.message-search-bar.users-section.status-aware-avatar" />
                        <span className={cx![styles::minW0, styles::overflowHidden]}
                            data-flx="channel.message-search-bar.users-section.min-w0">
                            {get_nickname(user, guild_id, None)}
                        </span>
                    </span>
                    <span className={styles::userTag} data-flx="channel.message-search-bar.users-section.user-tag">
                        {format_user_tag_for_streamer_mode(user)}
                    </span>
                </span>
            </div>
        </div>
    })
}

fn value_row(option: &crate::rules::search_filter_options::SearchValueOption) -> Node {
    labelled("values-section", Some(styles::valueOptionContent), jsx! {
        <div className={styles::valueOptionText} data-flx="channel.message-search-bar.values-section.value-option-text">
            <div className={styles::valueOptionTitle} data-flx="channel.message-search-bar.values-section.value-option-title">
                <span className={styles::searchFilter} data-flx="channel.message-search-bar.values-section.search-filter">
                    {option.value}
                </span>
                {option.is_default.then(|| jsx! {
                    <span className={styles::valueOptionDefault}
                        data-flx="channel.message-search-bar.values-section.value-option-default">
                        {tr!("Default")}
                    </span>
                })}
            </div>
            {option.description.clone().map(|description| jsx! {
                <span className={styles::optionDescription}
                    data-flx="channel.message-search-bar.values-section.option-description">
                    {description}
                </span>
            })}
        </div>
    })
}

fn date_row(label: Str, value: Str) -> Node {
    labelled("date-section", None, jsx! {
        <div className={styles::optionText} data-flx="channel.message-search-bar.date-section.option-text">
            <div className={styles::optionTitle} data-flx="channel.message-search-bar.date-section.option-title">{label}</div>
            <div className={styles::optionDescription} data-flx="channel.message-search-bar.date-section.option-description">
                {value}
            </div>
        </div>
    })
}

fn known_user_row(user: &Rc<User>) -> Node {
    labelled("plaintext-section", None, jsx! {
        <span className={cx![styles::userRow, styles::gap2]} data-flx="channel.message-search-bar.plaintext-section.user-row">
            <StatusAwareAvatar user={user.clone()} size={16}
                data-flx="channel.message-search-bar.plaintext-section.status-aware-avatar" />
            <span className={cx![styles::minW0, styles::overflowHidden]}
                data-flx="channel.message-search-bar.plaintext-section.min-w0">
                {format_user_tag_for_streamer_mode(user)}
            </span>
        </span>
    })
}

fn row(rows: &Rows, index: usize, option: &Suggestion, guild_id: Option<Id>) -> Node {
    let (key, shown) = match option {
        Suggestion::Filter(option) => return filter_row(rows, index, option),
        Suggestion::User(user) => (user.id.to_string(), user_row(user, guild_id)),
        Suggestion::Channel(channel) => {
            let name = Some(resolve_channel_suggestion_display_name(channel)).filter(|name| !name.is_empty());
            let name = name.unwrap_or_else(|| tr!("Unnamed channel"));
            (channel.id.to_string(), labelled("channels-section", None, channel_row("channels-section", channel, name, false)))
        }
        Suggestion::Value(option) => (option.value.to_owned(), value_row(option)),
        Suggestion::Date { label, value } => (value.to_string(), date_row(label.clone(), value.clone())),
        Suggestion::UserFor(key, user) => (format!("{key}-user-{}", user.id), known_user_row(user)),
        Suggestion::ChannelFor(key, channel) => {
            let shown = channel_row("plaintext-section", channel, resolve_channel_suggestion_display_name(channel), true);
            (format!("{key}-channel-{}", channel.id), labelled("plaintext-section", None, shown))
        }
        Suggestion::History(entry) => {
            let shown = labelled("history-section", None, jsx! {
                <div className={styles::optionText} data-flx="channel.message-search-bar.history-section.option-text">
                    <span className={cx![styles::optionTitle, styles::historyOptionTitle]}
                        data-flx="channel.message-search-bar.history-section.option-title">
                        {format_entry_for_streamer_mode(entry).query}
                    </span>
                </div>
            });
            (format!("{}:{}", entry.query, entry.ts), shown)
        }
    };
    rows.option(key, index, shown)
}

fn history(rows: &Rows, shown: Vec<Node>) -> Node {
    let mut filters = shown;
    let entries = filters.split_off(rows.search.history_filters);
    let filters = Section::new("history-section", (FunnelIcon::ICON, FUNNEL, 12), tr!("Search filters")).around("filters".into(), filters);
    if entries.is_empty() {
        return filters;
    }
    let search = rows.search.clone();
    let clear = jsx! {
        <button type="button"
            onClick={move |event: MouseEvent| {
                event.prevent_default();
                event.stop_propagation();
                search.handle_history_clear();
            }}
            className={cx![styles::flex, styles::itemsCenter, styles::gap1]}
            data-flx="channel.message-search-bar.history-section.flex.prevent-default.button">
            <TrashIcon weight={Weight::Regular} size={rem_from_px(10.0)}
                data-flx="channel.message-search-bar.history-section.trash-icon" />
            {tr!("Clear")}
        </button>
    };
    let recent = Section::new("history-section", (ClockIcon::ICON, "clock-icon", 12), tr!("Recent searches"));
    let recent = Section { nth: "--2", beside: clear, ..recent }.around("history".into(), entries);
    jsx! { <>{filters}{recent}</> }
}

/// What plain text could mean, a part for each filter it would become.
fn plaintext(options: &[Suggestion], shown: Vec<Node>) -> Vec<Node> {
    let group = |option: &Suggestion| match option {
        Suggestion::UserFor(key, _) | Suggestion::ChannelFor(key, _) => Some(*key),
        _ => None,
    };
    let mut groups: Vec<(Option<&str>, Vec<Node>)> = Vec::new();
    for (option, row) in options.iter().zip(shown) {
        let group = group(option);
        match groups.last_mut().filter(|(last, _)| *last == group) {
            Some((_, rows)) => rows.push(row),
            None => groups.push((group, vec![row])),
        }
    }
    let section = |(group, rows): (Option<&str>, Vec<Node>)| {
        let title = group.map_or_else(|| tr!("Search filters"), |key| format!("{key}:").into());
        let icon = if group.is_some() { (MagnifyingGlassIcon::ICON, GLASS, 14) } else { (FunnelIcon::ICON, FUNNEL, 12) };
        let title = jsx! { <flx-i18n data-flx="channel.message-search-bar.plaintext-section.flx-i18n">{title}</flx-i18n> };
        Section::new("plaintext-section", icon, title).around(group.unwrap_or("filter-key").to_owned().into(), rows)
    };
    groups.into_iter().map(section).collect()
}

/// `renderAutocompleteContent`
pub fn render_suggestions(rows: &Rows, guild_id: Option<Id>) -> Node {
    let options = &rows.search.options;
    let shown: Vec<Node> = options.iter().enumerate().map(|(index, option)| row(rows, index, option, guild_id)).collect();
    let glass = (MagnifyingGlassIcon::ICON, GLASS, 14);
    let section = match rows.search.kind.get() {
        None => return Node::Empty,
        Some(AutocompleteType::History) => return history(rows, shown),
        Some(AutocompleteType::Plaintext) => return plaintext(options, shown).into_node(),
        Some(AutocompleteType::Filters) => {
            let title = jsx! {
                <flx-i18n data-flx="channel.message-search-bar.filter-option.filters-section.flx-i18n">{tr!("Search filters")}</flx-i18n>
            };
            Section::new("filter-option.filters-section", (FunnelIcon::ICON, FUNNEL, 12), title)
        }
        Some(AutocompleteType::Users) => Section::new("users-section", glass, tr!("Users")),
        Some(AutocompleteType::Channels) => Section::new("channels-section", glass, tr!("Channels")),
        Some(AutocompleteType::Values) => Section::new("values-section", (FunnelIcon::ICON, FUNNEL, 14), tr!("Values")),
        Some(AutocompleteType::Date) => Section::new("date-section", glass, tr!("Date options")),
    };
    section.around("only".into(), shown)
}
