// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/ChannelFollowModal.tsx and app/components/dialogs/shared/GuildComboboxRenderers.tsx

//! Relay's core refuses to follow a channel, so the window that says it worked is not written, and no
//! channel is ever marked mature, so neither are the two warnings about that.

use super::channel_icon::ChannelIcon;
use base::{tr, Id, Str};
use css::ChannelFollowModal as styles;
use shared::avatars::GuildIcon;
use shared::form_errors::form_submit;
use shared::avatars::GuildAcronym;
use state::channel::channel_follow_commands::follow_channel;
use state::channel::channel_follow_utils::{
    follow_descriptor, get_channel_follow_source_restriction, get_follow_target_channels, get_follow_target_guilds, ChannelFollowTarget,
};
use state::user::avatar_utils::get_guild_icon_url;
use state::{channels, guilds, Guild};
use std::rc::Rc;
use ui::combobox::{Combobox, ComboboxOption};
use ui::commands::modal_commands;
use ui::components::form::{use_form, Form, SetValue};
use ui::dialogs::{modal, ModalSize};
use ui::{field, Button, ButtonVariant, Trans};
use view::prelude::*;

#[derive(Clone, PartialEq, Default)]
struct FormInputs {
    guild_id: Option<Str>,
    channel_id: Option<Str>,
}

fn guild_row(guilds: &[Rc<Guild>], option: &ComboboxOption) -> Node {
    let guild = guilds.iter().find(|guild| option.value.as_deref() == Some(&*guild.id.to_string()));
    let picture = match guild.filter(|guild| guild.icon.is_some()) {
        Some(guild) => {
            let url = get_guild_icon_url(guild.id, guild.icon.as_deref(), false, None);
            jsx! {
                <div className={styles::guildAvatar} style={style! { "background-image" => format!("url({url})") }} aria-hidden="true"
                    data-flx="app.guild-combobox-renderers.render-row.avatar" />
            }
        }
        None => jsx! {
            <div className={styles::guildAvatarPlaceholder} aria-hidden="true" data-flx="app.guild-combobox-renderers.render-row.avatar-placeholder">
                <GuildAcronym name={option.label.clone()} dataFlx={Some("app.guild-combobox-renderers.render-row.avatar-placeholder-acronym".into())} />
            </div>
        },
    };
    jsx! {
        <div className={styles::guildOption} data-flx="app.guild-combobox-renderers.render-row.row-global">
            {picture}
            <span className={styles::optionLabel} data-flx="app.guild-combobox-renderers.render-row.label">{option.label.clone()}</span>
        </div>
    }
}

fn channel_row(targets: &[ChannelFollowTarget], option: &ComboboxOption) -> Node {
    let Some(target) = targets.iter().find(|target| option.value.as_deref() == Some(&*target.channel.id.to_string())) else {
        return Node::Empty;
    };
    let category = target.category_name.clone().filter(|name| !name.is_empty());
    jsx! {
        <div className={styles::channelOption} data-flx="channel.channel-follow-modal.channel-option">
            <ChannelIcon channel={target.channel.clone()} className={styles::channelIcon}
                data_flx="channel.channel-follow-modal.render-channel-option.channel-icon" />
            <span className={styles::optionLabel} data-flx="channel.channel-follow-modal.channel-option.label">{option.label.clone()}</span>
            {category.map(|name| jsx! {
                <span className={styles::categoryName} data-flx="channel.channel-follow-modal.channel-option.category">{name}</span>
            })}
        </div>
    }
}

#[component]
fn ChannelFollowModal(channel_id: Id) -> Node {
    let source = channels().get_channel(channel_id);
    let source_guild = source.as_ref().and_then(|source| guilds().get_guild(source.guild_id?));
    let restriction = source.as_deref().and_then(get_channel_follow_source_restriction);
    let found = Rc::new(get_follow_target_guilds(restriction));
    let form = use_form(FormInputs::default);
    let chosen = form.watch_all();
    let id_of = |text: &Option<Str>| text.as_deref().and_then(|text| text.parse::<Id>().ok());
    let targets = Rc::new(id_of(&chosen.guild_id).map(|id| get_follow_target_channels(id, restriction)).unwrap_or_default());
    let guild_options: Vec<_> = found.iter().map(|guild| ComboboxOption::new(guild.id.to_string(), guild.name.clone())).collect();
    let name_of = |name: &Option<Str>| name.clone().unwrap_or_else(|| tr!("Unknown channel"));
    let channel_options: Vec<_> =
        targets.iter().map(|target| ComboboxOption::new(target.channel.id.to_string(), name_of(&target.channel.name))).collect();
    let submit = form_submit(form, "channelId", &["guildId", "channelId"], move |data: FormInputs| async move {
        if let Some(target) = id_of(&data.channel_id) {
            follow_channel(channel_id, target).await?;
            modal_commands::pop();
        }
        Ok(())
    });
    let pick_guild = move |value: Option<Str>| {
        form.set_value(field!(guild_id), value, SetValue::default());
        form.set_value(field!(channel_id), None, SetValue::default());
        form.clear_error("channelId");
    };
    let title = tr!("Follow this channel");
    let pattern = format!("url({})", css::files::IMAGES_I_LIKE_FOOD_SVG);
    let has_guilds = !found.is_empty();
    let pickers = || jsx! {
        <>
            <Combobox label={tr!("Community")} value={chosen.guild_id.clone()} options={guild_options.clone()} onChange={pick_guild}
                placeholder={tr!("Select a community")}
                renderOption={with!((found) move |(option, _): (ComboboxOption, bool)| guild_row(&found, &option))}
                renderValue={with!((found) move |option: ComboboxOption| guild_row(&found, &option))}
                data-flx="channel.channel-follow-modal.guild-select" />
            <Combobox label={tr!("Channel")} value={chosen.channel_id.clone()} options={channel_options.clone()}
                onChange={move |value: Option<Str>| form.set_value(field!(channel_id), value, SetValue::default())}
                placeholder={tr!("Select a channel")} disabled={chosen.guild_id.is_none()} error={form.error("channelId")}
                renderOption={with!((targets) move |(option, _): (ComboboxOption, bool)| channel_row(&targets, &option))}
                renderValue={with!((targets) move |option: ComboboxOption| channel_row(&targets, &option))}
                data-flx="channel.channel-follow-modal.channel-select" />
            <p className={styles::hint} data-flx="channel.channel-follow-modal.hint">
                <Trans>"Communities and channels where you can't manage webhooks are hidden."</Trans>
            </p>
        </>
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="channel.channel-follow-modal.modal-root">
            <modal::ScreenReaderLabel text={title.clone()} />
            <Form onSubmit={submit} data-flx="channel.channel-follow-modal.form.submit">
                <div className={styles::banner} aria-hidden="true" data-flx="channel.channel-follow-modal.banner">
                    <div className={styles::patternImage} style={style! { "background-image" => pattern }} data-flx="channel.channel-follow-modal.pattern-image" />
                    <div className={styles::bannerRow} data-flx="channel.channel-follow-modal.banner-row">
                        {source_guild.map(|guild| jsx! {
                            <GuildIcon id={guild.id} name={guild.name.clone()} icon={guild.icon.clone()} sizePx={48.0}
                                className={styles::sourceGuildIcon} data-flx="channel.channel-follow-modal.source-guild-icon" />
                        })}
                        {source.map(|source| jsx! {
                            <div className={styles::sourceChip} data-flx="channel.channel-follow-modal.source-chip">
                                <ChannelIcon channel={source.clone()} className={styles::sourceChipIcon}
                                    data_flx="channel.channel-follow-modal.source-chip-icon" />
                                <span className={styles::sourceChipName} data-flx="channel.channel-follow-modal.source-chip-name">
                                    {name_of(&source.name)}
                                </span>
                            </div>
                        })}
                    </div>
                </div>
                <modal::Content contentClassName={styles::content} data-flx="channel.channel-follow-modal.modal-content">
                    <div className={styles::intro} data-flx="channel.channel-follow-modal.intro">
                        <h2 className={styles::title} data-flx="channel.channel-follow-modal.title">{title}</h2>
                        <p className={styles::description} data-flx="channel.channel-follow-modal.description">
                            <Trans>"Choose where its published messages should go. You can unfollow any time in Community settings → Webhooks."</Trans>
                        </p>
                    </div>
                    {if has_guilds { pickers() } else {
                        jsx! {
                            <div className={styles::emptyState} data-flx="channel.channel-follow-modal.empty-state">
                                <Trans>"You can't manage webhooks in any community. Ask an admin to follow this channel."</Trans>
                            </div>
                        }
                    }}
                </modal::Content>
                <modal::Footer data-flx="channel.channel-follow-modal.modal-footer">
                    <Button onClick={modal_commands::pop} variant={ButtonVariant::Secondary} data-flx="channel.channel-follow-modal.button.cancel">
                        {tr!("Cancel")}
                    </Button>
                    <Button type="submit" disabled={!has_guilds || chosen.guild_id.is_none() || chosen.channel_id.is_none()}
                        submitting={form.is_submitting()} data-flx="channel.channel-follow-modal.button.submit">
                        {follow_descriptor()}
                    </Button>
                </modal::Footer>
            </Form>
        </modal::Root>
    }
}

pub fn open(channel_id: Id) {
    modal_commands::push(move || jsx! { <ChannelFollowModal channel_id={channel_id} /> });
}
