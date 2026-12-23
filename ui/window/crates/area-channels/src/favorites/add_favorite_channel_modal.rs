// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/components/modals/AddFavoriteChannelModal.tsx

use crate::channel::channel_create_modal_utils::is_voice_like;
use crate::channel::channel_icon::ChannelIcon;
use base::constants::channel_constants::channel_types;
use base::{tr, Id};
use css::{AddFavoriteChannelModal as styles, SelectorModalStyles as selector};
use icons::MagnifyingGlassIcon;
use state::messaging::favorites::favorites;
use state::{channels, guilds, user_guild_settings, Channel};
use std::cmp::Ordering;
use std::rc::Rc;
use ui::checkbox::Checkbox;
use ui::combobox::{Combobox, ComboboxOption};
use ui::commands::modal_commands;
use ui::components::form::Input;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant};
use ui_base::scroller::Scroller;
use view::prelude::*;

struct ChannelWithCategory {
    channel: Rc<Channel>,
    category_name: Option<Str>,
}

fn can_be_favorite(kind: u32) -> bool {
    matches!(kind, channel_types::GUILD_TEXT | channel_types::GUILD_ANNOUNCEMENT | channel_types::GUILD_LINK) || is_voice_like(kind)
}

fn channels_to_choose(guild: Id, hides_muted: bool, query: &str) -> Vec<ChannelWithCategory> {
    let query = query.trim().to_lowercase();
    let all = channels().get_guild_channels(guild);
    let is_shown = |channel: &&Rc<Channel>| {
        can_be_favorite(channel.kind)
            && !(hides_muted && user_guild_settings().is_category_or_channel_muted(Some(guild), channel.id))
            && (query.is_empty() || channel.name.as_deref().is_some_and(|name| name.to_lowercase().contains(&query)))
    };
    let with_category = |channel: &Rc<Channel>| {
        let category = channel.parent_id.and_then(|parent| channels().get_channel(parent));
        ChannelWithCategory { channel: channel.clone(), category_name: category.and_then(|category| category.name.clone()) }
    };
    let mut shown: Vec<_> = all.iter().filter(is_shown).map(with_category).collect();
    shown.sort_by(|a, b| match (&a.category_name, &b.category_name) {
        (one, other) if one == other => a.channel.position.cmp(&b.channel.position),
        (None, _) => Ordering::Less,
        (_, None) => Ordering::Greater,
        (Some(one), Some(other)) => base::time::compare(one, other, "", "{}"),
    });
    shown
}

#[component]
fn ChannelRow(channel: Rc<Channel>, guild: Id, category: Option<Str>) -> Node {
    let id = channel.id;
    let is_favorite = favorites().get_channel(id).is_some();
    let toggle = move || {
        if is_favorite {
            favorites().remove_channel(id);
        } else {
            favorites().add_channel(id, guild, category.clone());
        }
    };
    jsx! {
        <div className={styles::channelRow} data-flx="expressions.add-favorite-channel-modal.channel-row">
            <div className={styles::channelIconContainer} data-flx="expressions.add-favorite-channel-modal.channel-icon-container">
                <ChannelIcon channel={channel.clone()} className={styles::channelIcon} data_flx="expressions.add-favorite-channel-modal.channel-icon" />
            </div>
            <span className={styles::channelName} data-flx="expressions.add-favorite-channel-modal.channel-name">{channel.name.clone()}</span>
            <div className={styles::channelActions} data-flx="expressions.add-favorite-channel-modal.channel-actions">
                <Button variant={if is_favorite { ButtonVariant::Secondary } else { ButtonVariant::Primary }} small={true} onClick={toggle}
                    data-flx="expressions.add-favorite-channel-modal.button.toggle-channel">
                    {if is_favorite { tr!("Remove") } else { tr!("Add") }}
                </Button>
            </div>
        </div>
    }
}

#[component]
fn AddFavoriteChannelModal(category: Option<Str>) -> Node {
    let all = guilds().get_guilds();
    let selected = use_state(|| all.first().map(|guild| guild.id));
    let hides_muted = use_state(|| false);
    let query = use_state(String::new);
    let options: Vec<_> = all.iter().map(|guild| ComboboxOption::new(guild.id.to_string(), guild.name.clone())).collect();
    let guild = selected.get().filter(|id| guilds().get_guild(*id).is_some());
    let list = guild.map(|guild| {
        let shown = channels_to_choose(guild, hides_muted.get(), &query.get());
        let mut before = None::<Str>;
        let rows: Vec<_> = shown
            .iter()
            .map(|ChannelWithCategory { channel, category_name }| {
                let shows_header = *category_name != before;
                before.clone_from(category_name);
                let header = shows_header.then(|| jsx! {
                    <div className={styles::categoryHeader} data-flx="expressions.add-favorite-channel-modal.category-header">
                        {category_name.clone().filter(|name| !name.is_empty()).unwrap_or_else(|| tr!("Uncategorised"))}
                    </div>
                });
                let row = jsx! { <ChannelRow channel={channel.clone()} guild={guild} category={category.clone()} /> };
                Node::keyed_fragment(Some(channel.id.to_string().into()), vec![header.unwrap_or_default(), row])
            })
            .collect();
        let rows = if rows.is_empty() {
            jsx! {
                <div className={styles::emptyState} data-flx="expressions.add-favorite-channel-modal.empty-state">{tr!("No channels available")}</div>
            }
        } else {
            jsx! { <>{rows}</> }
        };
        jsx! {
            <>
                <Checkbox className={styles::checkboxRow} checked={hides_muted.get()} onChange={move |hides| hides_muted.set(hides)}
                    data-flx="expressions.add-favorite-channel-modal.checkbox-row.set-hide-muted-channels">
                    <span className={styles::checkboxText} data-flx="expressions.add-favorite-channel-modal.checkbox-text">
                        {tr!("Hide muted channels")}
                    </span>
                </Checkbox>
                <Scroller className={styles::scrollerContainer} key="add-favorite-channel-scroller"
                    data-flx="expressions.add-favorite-channel-modal.scroller-container">
                    <div className={styles::channelList} data-flx="expressions.add-favorite-channel-modal.channel-list">{rows}</div>
                </Scroller>
            </>
        }
    });
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="expressions.add-favorite-channel-modal.modal-root">
            <modal::Header title={tr!("Add favourite channels")} data-flx="expressions.add-favorite-channel-modal.modal-header">
                <div className={selector::headerSearch} data-flx="expressions.add-favorite-channel-modal.div">
                    <Input value={query.get()} onChange={move |event: InputEvent| query.set(event.value())} placeholder={tr!("Search channels")}
                        leftIcon={jsx! {
                            <MagnifyingGlassIcon weight="bold" className={selector::searchIcon}
                                data-flx="expressions.add-favorite-channel-modal.magnifying-glass-icon" />
                        }}
                        className={selector::headerSearchInput} data-flx="expressions.add-favorite-channel-modal.input.set-search-query" />
                </div>
            </modal::Header>
            <modal::Content data-flx="expressions.add-favorite-channel-modal.modal-content">
                <modal::ContentLayout className={styles::pickerLayout} data-flx="expressions.add-favorite-channel-modal.modal-content-layout">
                    <div className={styles::selectContainer} data-flx="expressions.add-favorite-channel-modal.select-container">
                        <Combobox label={jsx! { <>{tr!("Select a community")}</> }} value={selected.get().map(|id| Str::from(id.to_string()))}
                            options={options} onChange={move |value: Option<Str>| selected.set(value.and_then(|value| value.parse().ok()))}
                            placeholder={tr!("Choose a community")} data-flx="expressions.add-favorite-channel-modal.select" />
                    </div>
                    {list}
                </modal::ContentLayout>
            </modal::Content>
        </modal::Root>
    }
}

/// `category`: where they are put; none stands above the categories.
pub fn open(category: Option<Str>) {
    modal_commands::push(move || jsx! { <AddFavoriteChannelModal category={category.clone()} /> });
}
