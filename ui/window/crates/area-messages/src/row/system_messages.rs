// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/{GuildJoin,PinSystem,RecipientAdd,RecipientRemove,ChannelNameChange,ChannelIconChange,Call}Message.tsx

use super::system_message::{system_message_data, SystemMessage, SystemMessageData, SystemMessageUsername};
use super::system_message_utils::get_guild_join_message;
use base::constants::channel_constants::channel_types;
use base::{texts, time, tr, Id};
use css::{
    CallMessage as call_styles, DirectionalIcons, GuildJoinMessage as join_styles, Message as styles, RecipientRemoveMessage as remove_styles,
};
use icons::{
    ArrowRightIcon, ImageSquareIcon, PencilSimpleIcon, PhoneIcon, PushPinIcon, UserMinusIcon, UserPlusIcon, Weight,
};
use shared::messaging::message_navigator::{go_to_message, MessageJumpOptions};
use state::component_bus as bus;
use state::slots;
use state::user::locale_utils::{get_current_locale, get_formatting_locale};
use state::{users, Message, User};
use std::rc::Rc;
use ui::{FocusRing, Trans};
use view::prelude::*;

fn name(message: &Rc<Message>, guild: Option<Id>, user: &Rc<User>) -> Node {
    jsx!(<SystemMessageUsername key={user.id.to_string()} author={user} guildId={guild} message={message} />)
}

/// The first person mentioned: who was added or removed.
fn mentioned(message: &Message) -> (Option<Id>, Option<Rc<User>>) {
    let id = message.mentions.first().map(|user| user.id);
    (id, id.and_then(|id| users().get_user(id)))
}

#[component]
pub fn GuildJoinMessage(message: Rc<Message>) -> Node {
    let Some(SystemMessageData { author, guild, .. }) = system_message_data(&message) else { return Node::Empty };
    let content = get_guild_join_message(message.id, name(&message, guild, &author));
    jsx! {
        <SystemMessage icon={ArrowRightIcon::ICON} iconWeight={Weight::Bold} iconClassName={cx![DirectionalIcons::mirrored, join_styles::icon]}
            message={message} messageContent={content} />
    }
}

#[component]
pub fn PinSystemMessage(message: Rc<Message>) -> Node {
    let Some(SystemMessageData { author, guild, .. }) = system_message_data(&message) else { return Node::Empty };
    let channel_id = message.channel_id;
    let pinned = message.message_reference.as_ref().and_then(|reference| reference.message_id.cloned());
    let own = message.id;
    let jump = move |_: MouseEvent| {
        if let Some(pinned) = pinned {
            let back = MessageJumpOptions { return_channel_id: Some(channel_id), return_to_message_id: Some(own), ..Default::default() };
            go_to_message(channel_id, pinned, back);
        }
    };
    let content = jsx! {
        <>
            {name(&message, guild, &author)}
            <Trans>{tr!(" pinned ")}</Trans>
            <button type="button" className={styles::systemMessageLink} onClick={jump}
                data-flx="channel.pin-system-message.system-message-link.jump-to-message.button">
                <Trans>{tr!("a message")}</Trans>
            </button>
            <Trans>{tr!(" to this channel. See ")}</Trans>
            <button type="button" className={styles::systemMessageLink}
                onClick={move |_: MouseEvent| bus::CHANNEL_PINS_OPEN.dispatch(Some(channel_id))}
                data-flx="channel.pin-system-message.system-message-link.open-pins.button">
                <Trans>{tr!("all pinned messages")}</Trans>
            </button>
            <Trans>"."</Trans>
        </>
    };
    jsx!(<SystemMessage icon={PushPinIcon::ICON} iconWeight={Weight::Fill} message={message} messageContent={content} />)
}

#[component]
pub fn RecipientAddMessage(message: Rc<Message>) -> Node {
    let Some(SystemMessageData { author, guild, .. }) = system_message_data(&message) else { return Node::Empty };
    let who = name(&message, guild, &author);
    let content = match mentioned(&message).1 {
        Some(added) => jsx! {
            <>
                {who}<Trans>{tr!(" added ")}</Trans>{name(&message, guild, &added)}<Trans>{tr!(" to the group.")}</Trans>
            </>
        },
        None => jsx!(<>{who}<Trans>{tr!(" added someone to the group.")}</Trans></>),
    };
    jsx! {
        <SystemMessage icon={UserPlusIcon::ICON} iconWeight={Weight::Bold} iconClassName={join_styles::icon} message={message}
            messageContent={content} />
    }
}

#[component]
pub fn RecipientRemoveMessage(message: Rc<Message>) -> Node {
    let Some(SystemMessageData { author, guild, .. }) = system_message_data(&message) else { return Node::Empty };
    let who = name(&message, guild, &author);
    let content = match mentioned(&message) {
        (Some(id), _) if id == author.id => jsx!(<>{who}<Trans>{tr!(" has left the group.")}</Trans></>),
        (_, Some(removed)) => jsx! {
            <>
                {who}<Trans>{tr!(" removed ")}</Trans>{name(&message, guild, &removed)}<Trans>{tr!(" from the group.")}</Trans>
            </>
        },
        _ => jsx!(<>{who}<Trans>{tr!(" removed someone from the group.")}</Trans></>),
    };
    jsx! {
        <SystemMessage icon={UserMinusIcon::ICON} iconWeight={Weight::Bold} iconClassName={remove_styles::icon} message={message}
            messageContent={content} />
    }
}

#[component]
pub fn ChannelNameChangeMessage(message: Rc<Message>) -> Node {
    let Some(SystemMessageData { author, guild, channel }) = system_message_data(&message) else { return Node::Empty };
    let who = name(&message, guild, &author);
    let new_name = message.content.clone();
    let content = if new_name.is_empty() {
        jsx!(<>{who}<Trans>{tr!(" changed the channel name.")}</Trans></>)
    } else {
        let is_group = channel.kind == channel_types::GROUP_DM;
        let still = if is_group { style! { "cursor" => "text", "text-decoration" => "none" } } else { style! {} };
        let flx = if is_group {
            "channel.channel-name-change-message.system-message-link"
        } else {
            "channel.channel-name-change-message.system-message-link--2"
        };
        jsx! {
            <>
                {who}
                <Trans>{tr!(" changed the channel name to ")}</Trans>
                <span className={styles::systemMessageLink} style={still} data-flx={flx}><Trans>{new_name}</Trans></span>
                <Trans>"."</Trans>
            </>
        }
    };
    jsx!(<SystemMessage icon={PencilSimpleIcon::ICON} iconWeight={Weight::Bold} message={message} messageContent={content} />)
}

#[component]
pub fn ChannelIconChangeMessage(message: Rc<Message>) -> Node {
    let Some(SystemMessageData { author, guild, .. }) = system_message_data(&message) else { return Node::Empty };
    let content = jsx!(<>{name(&message, guild, &author)}<Trans>{tr!(" changed the channel icon.")}</Trans></>);
    jsx!(<SystemMessage icon={ImageSquareIcon::ICON} iconWeight={Weight::Bold} message={message} messageContent={content} />)
}

fn format_duration_unit(value: u64, minutes: u64) -> Str {
    let label = time::local_number(value as f64, &get_formatting_locale(), "{}");
    match (minutes, value) {
        (525_600, 1) => tr!("1 year"),
        (43_800, 1) => tr!(texts::ONE_MONTH_DURATION),
        (10_080, 1) => tr!(texts::ONE_WEEK_DURATION),
        (1_440, 1) => tr!(texts::ONE_DAY_DURATION),
        (60, 1) => tr!(texts::ONE_HOUR_DURATION),
        (_, 1) => tr!("a minute"),
        (525_600, _) => tr!("{countLabel} years", countLabel = label),
        (43_800, _) => tr!("{countLabel} months", countLabel = label),
        (10_080, _) => tr!("{countLabel} weeks", countLabel = label),
        (1_440, _) => tr!("{countLabel} days", countLabel = label),
        (60, _) => tr!("{countLabel} hours", countLabel = label),
        _ => tr!("{countLabel} minutes", countLabel = label),
    }
}

/// "2 hours and 5 minutes"
pub fn format_call_duration(duration_seconds: f64) -> Str {
    if duration_seconds < 60.0 {
        return tr!("a few seconds");
    }
    let mut remaining = (duration_seconds / 60.0).ceil().max(1.0) as u64;
    let mut parts = Vec::new();
    for minutes in [525_600, 43_800, 10_080, 1_440, 60, 1] {
        if remaining >= minutes {
            parts.push(format_duration_unit(remaining / minutes, minutes).to_string());
            remaining %= minutes;
        }
    }
    time::list(parts, &get_current_locale(), r#"{"style":"long","type":"conjunction"}"#).into()
}

#[component]
pub fn CallMessage(message: Rc<Message>) -> Node {
    let Some(SystemMessageData { author, guild, channel }) = system_message_data(&message) else { return Node::Empty };
    let Some(call) = message.call.clone() else { return Node::Empty };
    let current_user = users().current_user_id();
    let who = name(&message, guild, &author);
    let Some(ended) = call.ended_timestamp else {
        let join = slots::JOINABLE_CALL.call(channel.id).map(|join| jsx! {
            <>
                " "
                <FocusRing offset={-2}>
                    <button type="button" className={call_styles::callLink} onClick={move |_: MouseEvent| join.run()}
                        data-flx="channel.call-message.call-link.join-call.button">
                        {tr!("Join the call")}
                    </button>
                </FocusRing>
            </>
        });
        let content = jsx!(<>{who}<Trans>{tr!(" started a call.")}</Trans>{join}</>);
        return jsx! {
            <SystemMessage icon={PhoneIcon::ICON} iconWeight={Weight::Fill} iconClassName={cx![call_styles::icon, call_styles::iconActive]}
                message={message} messageContent={content} />
        };
    };
    let took_part = current_user.is_some_and(|user| call.participants.contains(&user) || user == author.id);
    let duration = format_call_duration(((ended - message.timestamp) / 1000.0).max(0.0));
    let (state_class, content) = if took_part {
        let lasted = tr!(" started a call that lasted {durationText}.", durationText = duration);
        (call_styles::iconEnded, jsx!(<>{who}<Trans>{lasted}</Trans></>))
    } else {
        let lasted = tr!(" that lasted {durationText}.", durationText = duration);
        (
            call_styles::iconMissed,
            jsx!(<><Trans>{tr!("You missed a call from ")}</Trans>{who}<Trans>{lasted}</Trans></>),
        )
    };
    jsx! {
        <SystemMessage icon={PhoneIcon::ICON} iconWeight={Weight::Fill} iconClassName={cx![call_styles::icon, state_class]}
            message={message} messageContent={content} />
    }
}
