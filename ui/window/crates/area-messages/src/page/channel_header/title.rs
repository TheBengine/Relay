// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelHeader.tsx: the icon, name and topic on its left

use super::use_channel_header_data::ChannelHeaderData;
use crate::page::channel_header_components::ChannelFollowButton;
use crate::page::channel_icon;
use crate::page::modals::channel_topic_modal::ChannelTopicModal;
use base::tr;
use css::{ChannelHeader as styles, Markup as markup_styles};
use icons::PencilIcon;
use markdown::{MarkdownContext, MarkdownOptions, SafeMarkdown};
use shared::controls::StatusAwareAvatar;
use shared::user_tag::UserTag;
use state::slots::{self, GroupAvatar, MenuFor};
use state::user::user_profile_commands::open_user_profile;
use state::Channel;
use std::rc::Rc;
use ui::commands::context_menu_commands::open_from_event;
use ui::commands::modal_commands;
use ui_base::focus_ring::FocusRing;
use ui_base::hooks::{use_text_overflow, TextOverflow};
use ui_base::tooltip::Tooltip;
use view::prelude::*;

/// `CHANNEL_HEADER_DM_AVATAR_SIZE_PX`
const DM_AVATAR_SIZE: u32 = 32;

pub(super) fn is_activation_key(key: &str) -> bool {
    matches!(key, "Enter" | " " | "Space" | "Spacebar")
}

fn stop(event: &MouseEvent) {
    event.prevent_default();
    event.stop_propagation();
}

/// Its name, with all of it in a tooltip when it is cut off.
#[component]
fn Name(name: Str, class_name: Option<&'static str>, data_flx: &'static str) -> Node {
    let element = use_ref(|| None::<HtmlElement>);
    let is_overflowing = use_text_overflow(element, Some(&name), TextOverflow::default());
    let text = if is_overflowing { name.clone() } else { Str::default() };
    jsx! {
        <Tooltip text={text}>
            <span ref={element} className={cx![styles::channelName, class_name]} data-flx={data_flx}>{name}</span>
        </Tooltip>
    }
}

fn dm_title(channel: &Rc<Channel>, data: &ChannelHeaderData) -> Option<Node> {
    let channel = channel.clone();
    let user = data.recipient.clone()?;
    let name = data.direct_message_name.clone();
    let label = match name.is_empty() {
        true => tr!("Open direct message profile"),
        false => tr!("Open profile for {name}", name = name.clone()),
    };
    let menu = with!((channel, user) move |e: MouseEvent| {
        stop(&e);
        open_from_event(&e, with!((channel, user) move |on_close: Callback| {
            slots::DM_CONTEXT_MENU.call(MenuFor { about: (channel.clone(), Some(user.clone())), on_close })
        }), Default::default());
    });
    let id = user.id;
    Some(jsx! {
        <FocusRing offset={-2}>
            <button type="button" className={styles::desktopButton} aria-label={label}
                onClick={move || { open_user_profile(id, None, false); }}
                onContextMenu={menu}
                data-flx="channel.channel-header.desktop-button.open-user-profile">
                <StatusAwareAvatar user={user.clone()} size={DM_AVATAR_SIZE} />
                <span className={styles::dmNameWrapper} data-flx="channel.channel-header.dm-name-wrapper--2">
                    <Name name={name} dataFlx="channel.channel-header.channel-name--4" />
                    {(user.bot || user.system).then(|| jsx! { <UserTag className={styles::userTag} system={user.system} data-flx="channel.channel-header.user-tag--2" /> })}
                </span>
            </button>
        </FocusRing>
    })
}

fn group_title(channel: &Rc<Channel>, data: &ChannelHeaderData) -> Node {
    let channel = channel.clone();
    let id = channel.id;
    let edit = move || slots::EDIT_GROUP.call(id);
    let menu = with!((channel) move |e: MouseEvent| {
        stop(&e);
        open_from_event(&e, with!((channel) move |on_close: Callback| {
            slots::GROUP_DM_CONTEXT_MENU.call(MenuFor { about: channel.clone(), on_close })
        }), Default::default());
    });
    jsx! {
        <FocusRing offset={-2}>
            <div className={styles::groupDmHeaderTrigger} role="button" aria-label={tr!("Edit group details")} tabIndex={0}
                onClick={edit}
                onContextMenu={menu}
                onKeyDown={move |e: KeyboardEvent| {
                    if is_activation_key(&e.key()) {
                        e.prevent_default();
                        edit();
                    }
                }}
                data-flx="channel.channel-header.group-dm-header-trigger.open-edit-group">
                <div className={styles::groupDmHeaderInner} data-flx="channel.channel-header.group-dm-header-inner">
                    {slots::GROUP_DM_AVATAR.call(GroupAvatar { channel: channel.clone(), size: DM_AVATAR_SIZE, hides_status: false })}
                    <div className={styles::dmNameWrapper} data-flx="channel.channel-header.dm-name-wrapper--3">
                        <Name name={&data.group_dm_name} className={styles::groupDmChannelName} dataFlx="channel.channel-header.channel-name--6" />
                    </div>
                </div>
                <PencilIcon className={styles::groupDmEditIcon} size={16} weight="bold" data-flx="channel.channel-header.group-dm-edit-icon" />
            </div>
        </FocusRing>
    }
}

#[component]
fn Topic(channel: Rc<Channel>, topic: Str) -> Node {
    let button = use_ref(|| None::<HtmlElement>);
    let is_overflowing = use_state(|| false);
    use_effect(topic.clone(), move || {
        let element = button.get()?;
        let frame = Rc::new(std::cell::Cell::new(None::<Frame>));
        let is_scheduled = Rc::new(std::cell::Cell::new(false));
        let schedule = with!((element, frame) move || {
            if is_scheduled.replace(true) {
                return;
            }
            let check = with!((element, is_scheduled) move |_| {
                is_scheduled.set(false);
                is_overflowing.set(element.scroll_width() - element.client_width() > 1);
            });
            frame.set(Some(Frame::next(check)));
        });
        schedule();
        let watch = ResizeWatch::new(&[&element], move |_| schedule());
        Some(move || {
            drop(watch);
            drop(frame.take());
        })
    });
    let id = channel.id;
    let open = move || modal_commands::push(modal_commands::modal(move || jsx! { <ChannelTopicModal channelId={id} /> }));
    let options = MarkdownOptions {
        disable_interactions: true,
        channel_id: Some(id),
        ..MarkdownOptions::of(MarkdownContext::RestrictedInlineReply)
    };
    jsx! { <>
        <span className={styles::topicDivider} data-flx="channel.channel-header.topic-divider">"•"</span>
        <div className={styles::topicContainer} data-flx="channel.channel-header.topic-container">
            <FocusRing offset={-2}>
                <div role="button" ref={button}
                    className={cx![markup_styles::markup, styles::topicButton, (is_overflowing.get(), styles::topicButtonOverflow)]}
                    onClick={open}
                    onKeyDown={move |e: KeyboardEvent| {
                        if is_activation_key(&e.key()) {
                            e.prevent_default();
                            open();
                        }
                    }}
                    tabIndex={0}
                    data-flx="channel.channel-header.topic-button.push">
                    <SafeMarkdown content={topic} options={options} />
                </div>
            </FocusRing>
        </div>
    </> }
}

fn channel_title(channel: &Rc<Channel>, data: &ChannelHeaderData) -> Node {
    let channel = channel.clone();
    let menu = with!((channel) move |e: MouseEvent| {
        let is_thread = channel.is_thread();
        if !is_thread && channel.guild_id.is_none() {
            return;
        }
        stop(&e);
        open_from_event(&e, with!((channel) move |on_close: Callback| {
            let asked = MenuFor { about: channel.clone(), on_close };
            if is_thread { slots::THREAD_CONTEXT_MENU.call(asked) } else { slots::CHANNEL_CONTEXT_MENU.call(asked) }
        }), Default::default());
    });
    jsx! {
        <div role="group" className={styles::channelInfoContainer} onContextMenu={menu}
            data-flx="channel.channel-header.channel-info-container.context-menu">
            {channel.is_thread().then(|| slots::THREAD_PARENT_CRUMB.call((channel.clone(), styles::channelIcon)))}
            {channel_icon(&channel, styles::channelIcon, "channel.channel-header.channel-icon--3")}
            <Name name={&data.channel_name} dataFlx="channel.channel-header.channel-name--8" />
            <ChannelFollowButton channel={&channel} className={styles::followButton} />
            {channel.topic.clone().filter(|topic| !topic.is_empty()).map(|topic| jsx! { <Topic channel={&channel} topic={topic} /> })}
        </div>
    }
}

pub(super) fn title(channel: &Rc<Channel>, data: &ChannelHeaderData) -> Node {
    if let Some(title) = dm_title(channel, data) {
        return title;
    }
    if data.is_group_dm {
        return group_title(channel, data);
    }
    if data.is_personal_notes {
        return jsx! {
            <div className={styles::avatarWrapper} data-flx="channel.channel-header.avatar-wrapper--2">
                {channel_icon(channel, styles::channelIcon, "channel.channel-header.channel-icon--2")}
                <Name name={&data.channel_name} dataFlx="channel.channel-header.channel-name--7" />
            </div>
        };
    }
    channel_title(channel, data)
}
