// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/AutocompleteChannel.tsx, AutocompleteCommand.tsx,
// AutocompleteCommandChoice.tsx, AutocompleteCommandOptionalAdd.tsx, AutocompleteMeme.tsx and AutocompleteSticker.tsx

use super::autocomplete_expression_icons::{AutocompleteMemePreview, AutocompleteStickerIcon};
use super::autocomplete_item::AutocompleteItem;
use super::autocomplete_types::{AutocompleteList, AutocompleteOption};
use base::Str;
use css::AutocompleteChannel as channel_styles;
use css::AutocompleteEmoji as emoji_styles;
use icons::{Icon, ShieldIcon, Weight};
use state::expressions::guild_sticker::GuildSticker;
use state::messaging::highlight_commands;
use state::slots;
use view::prelude::*;

/// Every option in turn, drawn by the first of `row`s that knows it.
pub fn rows(list: &AutocompleteList, row: impl Fn(usize, &AutocompleteOption) -> Option<Node>) -> Node {
    list.options.iter().enumerate().filter_map(|(index, option)| row(index, option)).collect::<Vec<_>>().into_node()
}

/// `tags.join(', ')`, or nothing.
pub fn joined_tags(tags: &[Str]) -> Option<Str> {
    (!tags.is_empty()).then(|| tags.iter().map(|tag| &**tag).collect::<Vec<_>>().join(", ").into())
}

pub fn sticker_description(sticker: &GuildSticker) -> Option<Str> {
    joined_tags(&sticker.tags).or_else(|| Some(sticker.description.clone()))
}

pub fn autocomplete_channel(list: &AutocompleteList) -> Node {
    rows(list, |index, option| match option {
        AutocompleteOption::RolesNavigation(label) => {
            let icon = jsx! {
                <Icon icon={ShieldIcon::ICON} weight={Weight::Fill} className={channel_styles::channelIcon}
                    data-flx="channel.autocomplete-channel.shield-icon" />
            };
            Some(jsx! {
                <AutocompleteItem key="navigation-roles" list={list.clone()} index={index} icon={icon} name={label.clone().into_node()}
                    data-flx="channel.autocomplete-channel.autocomplete-item.select-navigation" />
            })
        }
        AutocompleteOption::Channel(channel) => {
            let id = channel.id;
            let icon = slots::CHANNEL_ICON.is_filled().then(|| {
                slots::CHANNEL_ICON.call(slots::ChannelIcon {
                    channel: Some(id),
                    kind: channel.kind,
                    class_name: channel_styles::channelIcon.into(),
                    data_flx: "channel.autocomplete-channel.channel-icon".into(),
                    size: None,
                })
            });
            let highlight = Callback::<()>::new(move |()| highlight_commands::highlight_channel(id));
            Some(jsx! {
                <AutocompleteItem key={id} list={list.clone()} index={index} icon={icon}
                    name={channel.name.clone().unwrap_or_default().into_node()} on_mouse_enter={highlight}
                    data-flx="channel.autocomplete-channel.autocomplete-item.select" />
            })
        }
        _ => None,
    })
}

pub fn autocomplete_command(list: &AutocompleteList) -> Node {
    rows(list, |index, option| {
        let (key, name, description, flx) = match option {
            AutocompleteOption::Command(command) => {
                (command.name.clone(), command.name.clone(), command.description.clone(), "channel.autocomplete-command.autocomplete-item.select")
            }
            AutocompleteOption::CommandChoice { name, value } => {
                (value.clone(), name.clone(), Str::default(), "channel.autocomplete-command-choice.autocomplete-item.select")
            }
            AutocompleteOption::CommandOptionalAdd { name, description } => (
                name.clone(),
                name.clone(),
                description.clone(),
                "channel.autocomplete-command-optional-add.autocomplete-item.select",
            ),
            _ => return None,
        };
        Some(jsx! {
            <AutocompleteItem key={key} list={list.clone()} index={index} name={name.into_node()} description={description}
                data-flx={flx} />
        })
    })
}

pub fn autocomplete_meme(list: &AutocompleteList) -> Node {
    rows(list, |index, option| {
        let AutocompleteOption::Meme(meme) = option else { return None };
        let icon = jsx! {
            <div className={emoji_styles::memeIconWrapper} data-flx="channel.autocomplete-meme.meme-icon-wrapper">
                <AutocompleteMemePreview meme={meme.clone()} />
            </div>
        };
        Some(jsx! {
            <AutocompleteItem key={meme.id} list={list.clone()} index={index} name={meme.name.clone().into_node()}
                description={joined_tags(&meme.tags)} icon={icon} data-flx="channel.autocomplete-meme.autocomplete-item.select" />
        })
    })
}

pub fn autocomplete_sticker(list: &AutocompleteList) -> Node {
    rows(list, |index, option| {
        let AutocompleteOption::Sticker(sticker) = option else { return None };
        let icon = jsx! {
            <AutocompleteStickerIcon sticker={sticker.clone()} is_interacting={list.is_active(index)} area="sticker" />
        };
        Some(jsx! {
            <AutocompleteItem key={sticker.id} list={list.clone()} index={index} name={sticker.name.clone().into_node()}
                description={sticker_description(sticker)} icon={icon}
                data-flx="channel.autocomplete-sticker.autocomplete-item.select" />
        })
    })
}
