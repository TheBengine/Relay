// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/nodes/ComposerMentionPill.tsx, ComposerCustomEmoji.tsx,
// ComposerStandardEmoji.tsx and MentionTooltipContent.tsx

//! What stands in the text field for a mention or an emoji; crate `editor` asks for it through `COMPOSER_PILLS`.

use base::constants::channel_constants::channel_types;
use base::{tr, Id};
use css::{ComposerInline as styles, Markup, MentionRenderer, MentionTooltipContent};
use editor::composer::nodes::pills::{ComposerPills, CustomEmojiPill, MentionPill, StandardEmojiPill, COMPOSER_PILLS};
use editor::composer::textarea_segment_manager::MentionSegmentType;
use icons::{ShieldIcon, Weight};
use shared::controls::FLX;
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use shared::user_identity_row::UserIdentityRow;
use state::channel::channels::channels;
use state::emoji::emoji::emoji;
use state::expressions::custom_emoji_image_url::build_custom_emoji_url;
use state::expressions::emoji_utils::get_emoji_url;
use state::guild::guilds::guilds;
use state::slots::{ChannelIcon, CHANNEL_ICON};
use state::user::nickname_utils::{format_user_tag_for_streamer_mode, get_nickname};
use state::user::users::users;
use state::User;
use std::rc::Rc;
use ui_base::floating::Placement;
use ui_base::tooltip::{use_hover_floating_tooltip, HoverFloatingTooltipSurface, HoverFloatingTooltipTrigger, Tooltip};
use view::prelude::*;

const EXPRESSION_TOOLTIP_DELAY_MS: i32 = 500;
/// Keeps the icon and the name on one line.
const ICON_LABEL_JOINER: &str = "\u{2060}";

/// Gives the text fields inside `children` the drawing of their mentions and emojis.
#[component]
pub fn WithComposerPills(guild_id: Option<Id>, channel_id: Option<Id>, children: Node) -> Node {
    let pills = use_memo((guild_id, channel_id), || ComposerPills {
        mention: Some(Callback::new(move |pill: MentionPill| {
            jsx! { <ComposerMentionPill pill={pill} guild_id={guild_id} channel_id={channel_id} /> }
        })),
        custom_emoji: Some(Callback::new(|pill: CustomEmojiPill| jsx! { <ComposerCustomEmoji pill={pill} /> })),
        standard_emoji: Some(Callback::new(|pill: StandardEmojiPill| jsx! { <ComposerStandardEmoji pill={pill} /> })),
    });
    COMPOSER_PILLS.provide(pills, children)
}

#[component]
fn IconMentionPill(mention_type: &'static str, icon: Node, label: Str) -> Node {
    jsx! {
        <span className={Markup::mention} contentEditable="false" data-lexical-mention-type={mention_type}
            data-flx="lexical.composer.nodes.composer-mention-pill.icon-mention-pill.span">
            {icon}
            <span data-flx="messaging.markdown.renderers.mention-label.joiner">{ICON_LABEL_JOINER}</span>
            <span className={MentionRenderer::label} data-flx="messaging.markdown.renderers.mention-label.span">{label}</span>
        </span>
    }
}

#[component]
fn ComposerMentionPill(pill: MentionPill, guild_id: Option<Id>, channel_id: Option<Id>) -> Node {
    let MentionPill { mention_type, mention_id, display } = pill;
    let id = Id::parse(&mention_id);
    match mention_type {
        MentionSegmentType::Channel => channel_pill(id, &display),
        MentionSegmentType::Navigation => jsx! {
            <IconMentionPill
                mention_type="navigation"
                icon={jsx! {
                    <ShieldIcon weight={Weight::Fill} className={MentionRenderer::channelIcon}
                        data-flx="lexical.composer.nodes.composer-mention-pill.shield-icon" />
                }}
                label={tr!("Roles")}
            />
        },
        MentionSegmentType::User => match id.and_then(|id| users().get_user(id)) {
            Some(user) => jsx! { <UserPill user={user} guild_id={guild_id} channel_id={channel_id} /> },
            None => user_pill(display, None),
        },
        MentionSegmentType::Role => {
            let role = guild_id.zip(id).and_then(|(guild, id)| guilds().get_guild_role(guild, id));
            let name = role.map_or_else(|| tr!("Unknown role"), |role| role.name.clone().into());
            jsx! {
                <span className={Markup::mention} contentEditable="false" data-lexical-mention-type="role"
                    data-flx="lexical.composer.nodes.composer-mention-pill.span--6">
                    <span className={MentionRenderer::label}
                        data-flx="lexical.composer.nodes.composer-mention-pill.span--7">{format!("@{name}")}</span>
                </span>
            }
        }
        other => jsx! {
            <span className={Markup::mention} contentEditable="false" data-lexical-mention-type={other.as_str()}
                data-flx="lexical.composer.nodes.composer-mention-pill.span--8">
                <span className={MentionRenderer::label}
                    data-flx="lexical.composer.nodes.composer-mention-pill.span--9">{display}</span>
            </span>
        },
    }
}

fn channel_pill(id: Option<Id>, display: &str) -> Node {
    let channel = id.and_then(|id| channels().get_channel(id));
    let label: Str = match channel.as_ref().and_then(|channel| channel.name.clone()) {
        Some(name) => name.into(),
        None => String::from(display.strip_prefix('#').unwrap_or(display)).into(),
    };
    let kind = channel.as_ref().map_or(channel_types::GUILD_TEXT, |channel| channel.kind);
    if kind == channel_types::GUILD_CATEGORY {
        return jsx! {
            <span contentEditable="false" data-lexical-mention-type="channel"
                data-flx="lexical.composer.nodes.composer-mention-pill.span">{"#"}{label}</span>
        };
    }
    let icon = CHANNEL_ICON.call(ChannelIcon {
        channel: channel.map(|channel| channel.id),
        kind,
        class_name: MentionRenderer::channelIcon.into(),
        data_flx: "lexical.composer.nodes.composer-mention-pill.channel-icon".into(),
        size: None,
    });
    jsx! { <IconMentionPill mention_type="channel" icon={icon} label={label} /> }
}

fn user_pill(label: Str, other_tag: Option<Str>) -> Node {
    jsx! {
        <span className={Markup::mention} contentEditable="false" data-lexical-mention-type="user"
            data-flx="lexical.composer.nodes.composer-mention-pill.span--4">
            <span className={MentionRenderer::label}
                data-flx="lexical.composer.nodes.composer-mention-pill.span--5">{label}</span>
            {other_tag.map(|tag| jsx! {
                <span className={styles::srOnly} data-flx="lexical.composer.nodes.composer-mention-pill.sr-only">
                    {tr!("Full user tag: {tag}", tag)}
                </span>
            })}
        </span>
    }
}

/// With who it is while the pointer rests on it.
#[component]
fn UserPill(user: Rc<User>, guild_id: Option<Id>, channel_id: Option<Id>) -> Node {
    let tooltip = use_hover_floating_tooltip(300, Placement::TOP);
    let label: Str = format!("@{}", get_nickname(&user, guild_id, channel_id)).into();
    let tag: Str = format!("@{}", format_user_tag_for_streamer_mode(&user)).into();
    let other_tag = (tag != label).then_some(tag);
    jsx! { <>
        <HoverFloatingTooltipTrigger tooltip={tooltip.clone()}>{user_pill(label, other_tag)}</HoverFloatingTooltipTrigger>
        <HoverFloatingTooltipSurface tooltip={tooltip} data-flx="lexical.mention-tooltip-content.surface">
            <flx-lexical-mention-tooltip-card className={cx![FLX, MentionTooltipContent::card]}
                data-flx="lexical.composer.nodes.mention-tooltip-content.mention-with-tooltip.card">
                <UserIdentityRow user={user} guild_id={guild_id} channel_id={channel_id} />
            </flx-lexical-mention-tooltip-card>
        </HoverFloatingTooltipSurface>
    </> }
}

#[component]
fn ComposerCustomEmoji(pill: CustomEmojiPill) -> Node {
    let id = Id::parse(&pill.emoji_id);
    let record = id.and_then(|id| emoji().get_emoji_by_id(id));
    let is_animatable = record.as_ref().map_or(pill.animated, |record| record.animated);
    let moves = use_should_animate(ShouldAnimateKind::Emoji, is_animatable, false, false);
    let guild = record.and_then(|record| record.guild_id).and_then(|id| guilds().get_guild(id));
    let name = pill.display.clone();
    let label = match guild.map(|guild| guild.name.clone()).filter(|name| !name.is_empty()) {
        Some(community) => {
            tr!("Custom emoji {emojiName} from {communityName}", emojiName = &name, communityName = &community)
        }
        None => tr!("Custom emoji {emojiName} from a community", emojiName = &name),
    };
    let src = id.map_or_else(Str::default, |id| build_custom_emoji_url(id, is_animatable && moves, None));
    jsx! {
        <Tooltip text={name} delay={EXPRESSION_TOOLTIP_DELAY_MS}>
            <img src={src} alt={label.clone()} aria-label={label} className={styles::customEmoji} draggable="false"
                contentEditable="false" data-flx="lexical.composer.nodes.composer-custom-emoji.custom-emoji" />
        </Tooltip>
    }
}

#[component]
fn ComposerStandardEmoji(pill: StandardEmojiPill) -> Node {
    let StandardEmojiPill { surrogate, url, display } = pill;
    let src = match url {
        Some(url) => Some(Str::from(url)),
        None => get_emoji_url(&surrogate),
    };
    let picture = match src.filter(|src| !src.is_empty()) {
        Some(src) => jsx! {
            <img src={src} alt={display.clone()} aria-label={display.clone()} className={styles::customEmoji} draggable="false"
                contentEditable="false" data-flx="lexical.composer.nodes.composer-standard-emoji.custom-emoji" />
        },
        None => jsx! {
            <span className="emoji" role="img" aria-label={display.clone()} contentEditable="false"
                data-flx="lexical.composer.nodes.composer-standard-emoji.emoji">{surrogate}</span>
        },
    };
    jsx! { <Tooltip text={display} delay={EXPRESSION_TOOLTIP_DELAY_MS}>{picture}</Tooltip> }
}
