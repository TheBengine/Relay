// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/components/quick_switcher/QuickSwitcherModal.tsx (ResultRow) and
// search/utils/QuickSwitcherModalUtils.tsx

use super::entry::{Entry, Target};
use super::switch_to::{open_result_menu, switch_to};
use base::constants::channel_constants::channel_types;
use base::{tr, Str};
use css::QuickSwitcherModal as styles;
use icons::{ArrowRightIcon, HouseIcon, Icon, StarIcon, Weight};
use shared::avatar::StatusAwareAvatar;
use shared::channel_origin_icon::ChannelOriginIcon;
use shared::controls::group_dm_avatar;
use shared::guild_icon::GuildIcon;
use shared::mention_badge::MentionBadge;
use state::{channels, guilds, read_states};
use ui::utils::keyboard_utils::is_keyboard_activation_key;
use ui_base::focus_ring::{FocusRing, Offset};
use view::prelude::*;

const ICON_SIZE: u32 = 24;

/// What stands beside a result's name, and all of it as one sentence.
pub struct ResultMetadata {
    guild_name: Option<Str>,
    pub label: String,
    mention_count: u32,
    subtext: Option<Str>,
    unread_count: u32,
}

pub fn get_result_metadata(result: &Entry) -> ResultMetadata {
    let channel_id = result.channel_id();
    let unread_count = channel_id.map_or(0, |id| read_states().get_unread_count(id));
    let mention_count = channel_id.map_or(0, |id| read_states().get_mention_count(id));
    let (subtext, guild_name) = match &result.target {
        Target::TextChannel(channel) | Target::VoiceChannel(channel) => {
            let parent = channel.parent_id.and_then(|id| channels().get_channel(id));
            let category = parent.filter(|parent| parent.kind == channel_types::GUILD_CATEGORY);
            let category = category.and_then(|category| category.name.clone());
            let guild = channel.guild_id.and_then(|id| guilds().get_guild(id));
            (category, guild.map(|guild| guild.name.clone()))
        }
        _ => (result.subtitle.clone(), None),
    };
    let subtext = subtext.filter(|text| !text.is_empty());
    let guild_name = guild_name.filter(|name| !name.is_empty());
    let mentions = (mention_count > 0)
        .then(|| tr!("{mentionCount, plural, one {# mention} other {# mentions}}", mentionCount = mention_count));
    let unread = (unread_count > 0)
        .then(|| tr!("{unreadCount, plural, one {# unread} other {# unread}}", unreadCount = unread_count));
    let parts = [Some(result.title.clone()), subtext.clone(), guild_name.clone(), mentions, unread];
    let label = parts.into_iter().flatten().collect::<Vec<Str>>().join(", ");
    ResultMetadata { guild_name, label, mention_count, subtext, unread_count }
}

fn result_icon(result: &Entry, is_highlight: bool) -> Node {
    let avatar = |content: Node| jsx! {
        <div className={styles::avatar} data-flx="search.quick-switcher.quick-switcher-modal.result-row.div--3">{content}</div>
    };
    match &result.target {
        Target::User(user, _) => avatar(jsx! { <StatusAwareAvatar user={user.clone()} size={ICON_SIZE} /> }),
        Target::GroupDm(channel) => avatar(group_dm_avatar(channel, ICON_SIZE)),
        Target::TextChannel(channel) | Target::VoiceChannel(channel) => avatar(jsx! {
            <ChannelOriginIcon channel={channel} highlighted={is_highlight} size={f64::from(ICON_SIZE)} />
        }),
        Target::Guild(guild) => jsx! {
            <div className={styles::guildIcon} data-flx="search.quick-switcher.quick-switcher-modal.result-row.div--4">
                <GuildIcon id={guild.id} name={&guild.name} icon={guild.icon.clone()} sizePx={f64::from(ICON_SIZE)} />
            </div>
        },
        Target::Favorites => jsx! {
            <StarIcon weight={Weight::Fill} className={styles::optionIcon}
                data-flx="search.quick-switcher-modal-utils.render-icon.star-icon" />
        },
        Target::Home => jsx! {
            <HouseIcon weight={Weight::Fill} className={styles::optionIcon}
                data-flx="search.quick-switcher-modal-utils.render-icon.house-icon" />
        },
        Target::Settings(tab, _) => jsx! {
            <Icon icon={tab.icon} weight={Weight::Fill} className={styles::optionIcon}
                data-flx="search.quick-switcher-modal-utils.render-icon.settings-result-settings-tab-icon" />
        },
        Target::Link(_) | Target::DeepLink(_) => jsx! {
            <ArrowRightIcon weight={Weight::Bold} className={styles::optionIcon}
                data-flx="search.quick-switcher-modal-utils.render-icon.arrow-right-icon" />
        },
        Target::Header => Node::Empty,
    }
}

pub struct RowPlace {
    pub option_id: String,
    pub is_selected: bool,
    pub position: usize,
    pub set_size: usize,
}

pub fn result_row(result: &Entry, place: RowPlace, on_hover: impl Fn() + 'static) -> Node {
    let RowPlace { option_id, is_selected, position, set_size } = place;
    let ResultMetadata { guild_name, label, mention_count, subtext, unread_count } = get_result_metadata(result);
    let is_channel = matches!(result.target, Target::TextChannel(_) | Target::VoiceChannel(_));
    let is_user = matches!(result.target, Target::User(..));
    let is_highlight =
        (unread_count > 0 || mention_count > 0) && (is_channel || matches!(result.target, Target::GroupDm(_)));
    let (clicked, pressed, pointed) = (result.clone(), result.clone(), result.clone());
    jsx! {
        <FocusRing key={result.key()} offset={Offset::all(-2.0)}>
            <div id={option_id} role="option" aria-label={label} aria-selected={is_selected} aria-posinset={position.to_string()}
                aria-setsize={set_size.to_string()} className={cx![styles::option, (is_selected, styles::optionActive)]}
                onMouseEnter={move || on_hover()}
                onMouseDown={|event: MouseEvent| if event.button() == 0 { event.prevent_default() }}
                onClick={move |event: MouseEvent| {
                    event.prevent_default();
                    switch_to(&clicked);
                }}
                onKeyDown={move |event: KeyboardEvent| if is_keyboard_activation_key(&event.key()) {
                    event.prevent_default();
                    switch_to(&pressed);
                }}
                onContextMenu={move |event: MouseEvent| open_result_menu(&event, &pointed)}
                tabIndex={-1} data-flx="search.quick-switcher.quick-switcher-modal.result-row.option.click">
                <div className={styles::optionContent} data-flx="search.quick-switcher.quick-switcher-modal.result-row.div--2">
                    {result_icon(result, is_highlight)}
                    <div className={cx![styles::optionText, (is_highlight, styles::optionHighlight)]}
                        data-flx="search.quick-switcher.quick-switcher-modal.result-row.div--5">
                        <div className={styles::optionPrimary}
                            data-flx="search.quick-switcher.quick-switcher-modal.result-row.div--6">
                            <div className={styles::optionTitle}
                                data-flx="search.quick-switcher.quick-switcher-modal.result-row.div--7">
                                {&result.title}
                            </div>
                            {(mention_count > 0).then(|| jsx! {
                                <span className={styles::optionMention}
                                    data-flx="search.quick-switcher.quick-switcher-modal.result-row.span">
                                    <MentionBadge mentionCount={mention_count} size="small" />
                                </span>
                            })}
                            {subtext.map(|subtext| jsx! {
                                <div className={cx![styles::optionDescription, (is_channel, styles::optionCategory), (is_user, styles::optionUserTag)]}
                                    data-flx="search.quick-switcher.quick-switcher-modal.result-row.div--8">
                                    {subtext}
                                </div>
                            })}
                        </div>
                        {guild_name.map(|name| jsx! {
                            <div className={styles::optionMeta}
                                data-flx="search.quick-switcher.quick-switcher-modal.result-row.div--9">
                                {name}
                            </div>
                        })}
                    </div>
                </div>
            </div>
        </FocusRing>
    }
}
