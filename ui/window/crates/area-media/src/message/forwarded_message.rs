// SPDX-License-Identifier: AGPL-3.0-or-later
// From ForwardedMessageContent and ForwardedFromSource in fluxer_app/src/features/channel/components/MessageAttachments.tsx

use super::message_attachments::{files, previews};
use super::sticker_item::stickers;
use crate::embeds::embed_link::LinkContext;
use crate::messaging::forwarded_message_utils::{forwarded_from, is_direct, ForwardedFrom};
use crate::place::MediaPlace;
use base::constants::channel_constants::channel_types::{DM, GROUP_DM};
use base::tr;
use base::wire::MessageSnapshot;
use css::{DirectionalIcons, Markup, Message as message_styles, MessageAttachments as styles};
use icons::{ArrowBendUpRightIcon, CaretRightIcon};
use shared::messaging::message_copy_text_utils::{build_message_snapshot_copy_text, CopyContext};
use markdown::{MarkdownContext, MarkdownOptions, SafeMarkdown};
use shared::avatars::Avatar;
use shared::avatars::GuildIcon;
use shared::timestamp_with_tooltip::TimestampWithTooltip;
use state::slots::{ChannelIcon, GroupAvatar, OpenChannel, CHANNEL_ICON, GROUP_DM_AVATAR, OPEN_CHANNEL};
use state::{user_settings, Message};
use std::rc::Rc;
use ui::i18n::Trans;
use ui::FocusRing;
use view::prelude::*;

const ICON_SIZE: u32 = 16;

fn channel_icon(from: &ForwardedFrom) -> Node {
    let channel = &from.channel;
    if let Some(user) = from.user.clone().filter(|_| channel.kind == DM) {
        return jsx! {
            <div className={styles::forwardedSourceAvatar} data-flx="channel.message-attachments.render-channel-icon.forwarded-source-avatar">
                <Avatar user={user} size={ICON_SIZE} />
            </div>
        };
    }
    if channel.kind == GROUP_DM {
        return jsx! {
            <div className={styles::forwardedSourceAvatar} data-flx="channel.message-attachments.render-channel-icon.forwarded-source-avatar--2">
                {GROUP_DM_AVATAR.call(GroupAvatar { channel: channel.clone(), size: ICON_SIZE, hides_status: false })}
            </div>
        };
    }
    CHANNEL_ICON.call(ChannelIcon {
        channel: Some(channel.id),
        kind: channel.kind,
        class_name: styles::forwardedSourceIcon.into(),
        data_flx: "channel.message-attachments.render-channel-icon.forwarded-source-icon".into(),
        size: Some("1rem".into()),
    })
}

/// "Forwarded from", a button that leads there.
#[component]
fn ForwardedFromSource(message: Rc<Message>) -> Node {
    let Some(from) = forwarded_from(&message) else { return Node::default() };
    let name = |mark: &str, name: &Str| jsx! {
        <span
            className={styles::forwardedSourceName}
            data-flx={format!("channel.message-attachments.forwarded-from-source.forwarded-source-name{mark}")}
        >
            <Trans>{name}</Trans>
        </span>
    };
    let (mark, info) = if is_direct(&from.channel) {
        ("", jsx! { <>{channel_icon(&from)}{name("", &from.display_name)}</> })
    } else {
        let Some(guild) = &from.guild else { return Node::default() };
        ("--2", jsx! {
            <>
                <GuildIcon
                    id={guild.id}
                    name={guild.name.clone()}
                    icon={guild.icon.clone()}
                    className={Some(Str::from(styles::forwardedSourceGuildIcon))}
                    sizePx={Some(16.0)}
                />
                {name("--2", &guild.name)}
                <CaretRightIcon
                    className={cx![DirectionalIcons::mirrored, styles::forwardedSourceChevron]}
                    weight="bold"
                    size={12}
                    data-flx="channel.message-attachments.forwarded-from-source.forwarded-source-chevron"
                />
                {channel_icon(&from)}
                {name("--3", &from.display_name)}
            </>
        })
    };
    let flx = |name: &str| format!("channel.message-attachments.forwarded-from-source.{name}{mark}");
    let jump = move || {
        let Some(reference) = &message.message_reference else { return };
        if let Some(original) = reference.message_id.cloned() {
            let back: LinkContext = (Some(message.id), Some(message.channel_id));
            let (channel, message) = (reference.channel_id, Some(original));
            OPEN_CHANNEL.call(OpenChannel { channel, message, back, mention: false, shift: false });
        }
    };
    jsx! {
        <FocusRing>
            <button
                type="button"
                onClick={jump}
                className={styles::forwardedSourceButton}
                data-flx={flx("forwarded-source-button.jump-to-original")}
            >
                <span className={styles::forwardedSourceLabel} data-flx={flx("forwarded-source-label")}>
                    <Trans>{tr!("Forwarded from")}</Trans>
                </span>
                <span className={styles::forwardedSourceInfo} data-flx={flx("forwarded-source-info")}>{info}</span>
            </button>
        </FocusRing>
    }
}

fn text(message: &Rc<Message>, snapshot: &MessageSnapshot) -> Node {
    let options = MarkdownOptions {
        message_id: Some(message.id),
        channel_id: Some(message.channel_id),
        mention_channels: Rc::new(snapshot.mention_channels.cloned().unwrap_or_default()),
        ..MarkdownOptions::of(MarkdownContext::StandardWithJumbo)
    };
    jsx! {
        <div
            className={Markup::markup}
            data-search-highlight-scope="message"
            data-flx="channel.message-attachments.forwarded-message-content.div"
        >
            <SafeMarkdown content={snapshot.content.clone()} options={options} />
            {snapshot.edited_timestamp.value().map(|at| jsx! {
                <TimestampWithTooltip date={at.ms()} className={Some(Str::from(message_styles::editedTimestamp))}>
                    <span className={message_styles::editedLabel} data-flx="channel.message-attachments.forwarded-message-content.span">
                        {" "}
                        <Trans>{tr!("(edited)")}</Trans>
                    </span>
                </TimestampWithTooltip>
            })}
        </div>
    }
}

/// What was forwarded, behind a bar.
#[component]
pub fn ForwardedMessageContent(message: Rc<Message>, snapshot: MessageSnapshot, on_delete: Option<Callback<bool>>) -> Node {
    let copy_text = build_message_snapshot_copy_text(&snapshot, &CopyContext { channel_id: message.channel_id, mention_channels: None }, true);
    let copy_text = Some(copy_text).filter(|text| !text.is_empty());
    let place = MediaPlace {
        message: Some(message.clone()),
        snapshot_index: Some(0),
        on_delete: on_delete.clone(),
        ..MediaPlace::default()
    };
    let attachments = snapshot.attachments.cloned().filter(|list| !list.is_empty());
    let embeds = snapshot.embeds.cloned().filter(|list| !list.is_empty() && user_settings().render_embeds());
    let sticker_list = snapshot.stickers.cloned().unwrap_or_default();
    let flx = "channel.message-attachments.forwarded-message-content.stickers-container";
    jsx! {
        <div
            className={styles::forwardedContainer}
            data-message-copy-block={copy_text.is_some().then_some("true")}
            data-message-copy-text={copy_text}
            data-flx="channel.message-attachments.forwarded-message-content.forwarded-container"
        >
            <div className={styles::forwardedBar} data-flx="channel.message-attachments.forwarded-message-content.forwarded-bar" />
            <div className={styles::forwardedContent} data-flx="channel.message-attachments.forwarded-message-content.forwarded-content">
                <div className={styles::forwardedHeader} data-flx="channel.message-attachments.forwarded-message-content.forwarded-header">
                    <ArrowBendUpRightIcon
                        className={cx![DirectionalIcons::mirrored, styles::forwardedIcon]}
                        weight="bold"
                        data-flx="channel.message-attachments.forwarded-message-content.forwarded-icon"
                    />
                    <span className={styles::forwardedLabel} data-flx="channel.message-attachments.forwarded-message-content.forwarded-label">
                        <Trans>{tr!("Forwarded")}</Trans>
                    </span>
                </div>
                {(!snapshot.content.is_empty()).then(|| text(&message, &snapshot))}
                {attachments.map(|list| jsx! {
                    <div
                        className={styles::attachmentsContainer}
                        data-flx="channel.message-attachments.forwarded-message-content.attachments-container"
                    >
                        {files(&list.into(), &place)}
                    </div>
                })}
                {embeds.map(|list| jsx! {
                    <div
                        className={styles::attachmentsContainer}
                        data-flx="channel.message-attachments.forwarded-message-content.attachments-container--2"
                    >
                        {previews(&list.into(), &snapshot.content, &MediaPlace { snapshot_index: None, is_preview: true, ..place.clone() })}
                    </div>
                })}
                {stickers(&sticker_list, &message, None, on_delete.as_ref(), flx)}
                <ForwardedFromSource message={message.clone()} />
            </div>
        </div>
    }
}
