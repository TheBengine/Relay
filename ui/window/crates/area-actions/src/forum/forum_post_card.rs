// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/components/ForumPostCard.tsx

use super::forum_media::{first_media, is_visual_attachment, shows_spoilers};
use super::forum_post_context_menu::open_forum_post_context_menu;
use super::forum_post_list::is_pinned_post;
use super::forum_tag_pill::ForumTagPill;
use shared::forum_emoji::ForumEmoji;
use crate::threads::prevent_shift_selection;
use base::Permissions;
use base::wire::{self, Field, ReactionEmoji};
use base::{texts, tr, Str};
use css::Forum as styles;
use icons::{ChatCircleIcon, PlayIcon, PushPinSimpleIcon, Weight};
use shared::messaging::use_near_viewport::{use_near_viewport, NearViewportOptions};
use state::forum::forum_channel_utils::{get_default_reaction, get_forum_tags, is_media_channel};
use state::messaging::media_proxy_utils::{build_fit_inside_media_proxy_url, MediaProxyOptions};
use state::messaging::messaging_message::{Message, MessageOptions};
use state::messaging::reaction_commands::{add_reaction, remove_reaction};
use state::notification::message_notification_preview::build_message_notification_body;
use state::slots::{self, PostMedia};
use state::threads::channel_threads::last_activity_id;
use state::threads::thread_navigation::open_thread_from_event;
use state::user::date_formatting::{get_formatted_date_time, get_relative_date_string};
use state::user::locale_utils::get_formatting_locale;
use state::user::nickname_utils::get_nickname;
use state::{emoji, forum_posts, forum_read_state, navigation, permission, read_states, thread_memberships, users, Channel};
use std::rc::Rc;
use ui::utils::short_relative_time_labels::format_short_relative_time;
use ui_base::focus_ring::FocusRing;
use ui_base::theme::rem_from_px;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

const MAX_CARD_TAGS: usize = 3;
const LIST_THUMBNAIL_SIZE: f64 = 96.0;
const GRID_THUMBNAIL_SIZE: f64 = 480.0;

/// "1.2k"
fn format_compact_count(count: u32) -> Str {
    let options = js_sys::Object::new();
    if count >= 1000 {
        let _ = js_sys::Reflect::set(&options, &"notation".into(), &"compact".into());
        let _ = js_sys::Reflect::set(&options, &"maximumFractionDigits".into(), &1.into());
    }
    let locales = js_sys::Array::of1(&JsValue::from_str(&rx::untracked(get_formatting_locale)));
    let format = js_sys::Intl::NumberFormat::new(&locales, &options).format();
    let text = format.call1(&JsValue::UNDEFINED, &f64::from(count).into()).ok().and_then(|text| text.as_string());
    text.map_or_else(|| Str::from(count.to_string()), Str::from)
}

#[component]
fn DefaultReactionButton(forum: Rc<Channel>, post: Rc<Channel>, message: Rc<wire::Message>) -> Node {
    let Some(reaction) = get_default_reaction(&forum) else { return Node::Empty };
    let (id, name) = (reaction.emoji_id.cloned(), reaction.emoji_name.cloned());
    let known = message.reactions.value().and_then(|all| {
        all.iter().find(|entry| match id {
            Some(id) => entry.emoji.id.value() == Some(&id),
            None => Some(&entry.emoji.name) == name.as_ref(),
        })
    });
    let count = known.map_or(0, |known| known.count);
    let is_mine = known.is_some_and(|known| known.me.value() == Some(&true));
    let can_react = is_mine || count > 0 || permission().can(Permissions::ADD_REACTIONS, &*forum);
    let is_open = !post.is_locked() && !post.is_archived();
    let (post_id, message_id) = (post.id, message.id);
    let react = with!((name) move |event: MouseEvent| {
        event.stop_propagation();
        if !can_react {
            return;
        }
        let known = || id.map(|id| emoji().get_emoji_by_id(id).map_or(Str::Static("emoji"), |emoji| emoji.name.clone()));
        let name = name.clone().or_else(|| rx::untracked(known)).unwrap_or_default();
        let emoji = ReactionEmoji { id: id.map_or(Field::Null, Field::Is), name, ..Default::default() };
        if is_mine {
            remove_reaction(post_id, message_id, &emoji, None);
        } else {
            add_reaction(post_id, message_id, &emoji);
        }
    });
    jsx! {
        <FocusRing offset={-2.0} data-flx="forum.forum-post-card.default-reaction-button.focus-ring">
            <button
                type="button"
                className={cx![styles::reaction, (is_mine, styles::reactionActive)]}
                onClick={react}
                aria-pressed={is_mine}
                disabled={!can_react || !is_open}
                data-flx="forum.forum-post-card.default-reaction-button.reaction.click.button"
            >
                <ForumEmoji id={id} name={name} />
                {(count > 0).then(|| jsx! { <span data-flx="forum.forum-post-card.default-reaction-button.span">{count}</span> })}
            </button>
        </FocusRing>
    }
}

#[component]
fn CardHeader(forum: Rc<Channel>, post: Rc<Channel>, is_new: bool) -> Node {
    let tags = get_forum_tags(&forum, post.applied_tags());
    let more = tags.len().saturating_sub(MAX_CARD_TAGS);
    let pill = |tag: &wire::ForumTag| jsx! { <ForumTagPill key={tag.id.to_string()} tag={tag} /> };
    jsx! {
        <div className={styles::cardHeader} data-flx="forum.forum-post-card.card-header">
            {is_pinned_post(&post).then(|| jsx! {
                <PushPinSimpleIcon size={16} weight={Weight::Fill} aria-label={tr!("Pinned")} data-flx="forum.forum-post-card.push-pin-simple-icon" />
            })}
            {is_new.then(|| jsx! { <span className={styles::newBadge} data-flx="forum.forum-post-card.new-badge">{tr!("New")}</span> })}
            {tags.iter().take(MAX_CARD_TAGS).map(pill).collect::<Vec<_>>()}
            {(more > 0).then(|| jsx! { <span className={styles::tag} data-flx="forum.forum-post-card.tag">{format!("+{more}")}</span> })}
        </div>
    }
}

#[component]
fn CardFooter(forum: Rc<Channel>, post: Rc<Channel>, message: Option<Rc<wire::Message>>, unread: Option<u32>) -> Node {
    let at = last_activity_id(&post).timestamp();
    let count = post.message_count();
    let unread_label = |unread: u32| {
        let (short, long) = match unread {
            0 => (tr!("New"), tr!("New messages")),
            count => (
                tr!("{count, plural, one {# new} other {# new}}", count = count),
                tr!("{count, plural, one {# new message} other {# new messages}}", count = count),
            ),
        };
        jsx! {
            <span className={styles::cardUnreadLabel} data-flx="forum.forum-post-card.card-unread-label">
                <span aria-hidden={true} data-flx="forum.forum-post-card.unread-short">{short}</span>
                <span className={styles::srOnly} data-flx="forum.forum-post-card.unread-label">{long}</span>
            </span>
        }
    };
    jsx! {
        <div className={styles::cardFooter} data-flx="forum.forum-post-card.card-footer">
            {message.map(|message| jsx! { <DefaultReactionButton forum={forum} post={&post} message={message} /> })}
            {post.has_message_count().then(|| jsx! {
                <span className={styles::cardMeta} data-flx="forum.forum-post-card.card-meta">
                    <ChatCircleIcon size={rem_from_px(14.0)} weight={Weight::Fill} aria-hidden={true} data-flx="forum.forum-post-card.chat-circle-icon--2" />
                    <span aria-hidden={true} data-flx="forum.forum-post-card.message-count">{format_compact_count(count)}</span>
                    <span className={styles::srOnly} data-flx="forum.forum-post-card.message-count-label">
                        {tr!(texts::MESSAGE_COUNT, count = count)}
                    </span>
                </span>
            })}
            <div className={styles::cardFooterRest} data-flx="forum.forum-post-card.card-footer-rest">
                <span className={styles::cardFooterAnchor} aria-hidden={true} data-flx="forum.forum-post-card.card-footer-anchor" />
                <Tooltip text={get_formatted_date_time(at)} data-flx="forum.forum-post-card.card-time-tooltip">
                    <time className={styles::cardTime} dateTime={wire::When::from_ms(at).iso()} data-flx="forum.forum-post-card.card-time">
                        <span aria-hidden={true} data-flx="forum.forum-post-card.time-short">{format_short_relative_time(at, false)}</span>
                        <span className={styles::srOnly} data-flx="forum.forum-post-card.time-label">{get_relative_date_string(at)}</span>
                    </time>
                </Tooltip>
                {unread.map(unread_label)}
            </div>
        </div>
    }
}

/// How many messages are unread; `Some(0)`: some, but nobody knows how many.
fn unread_messages(post: &Channel) -> Option<u32> {
    if thread_memberships().is_member(post.id) {
        return read_states().has_unread(post.id).then(|| read_states().get_unread_count(post.id));
    }
    Some(forum_read_state().get_post_unread_count(post.id)).filter(|count| *count > 0)
}

#[component]
pub fn ForumPostCard(forum: Rc<Channel>, post: Rc<Channel>, grid: bool) -> Node {
    let card = use_ref(|| None::<HtmlElement>);
    // Outside `None`: not known yet; inside: the message was deleted.
    let first_message = forum_posts().get_first_message(post.id);
    let options = MessageOptions { skip_reaction_hydration: true, ..Default::default() };
    let record = use_memo(first_message.clone(), || {
        first_message.clone().flatten().map(|message| Rc::new(Message::with_options(&message, options)))
    });
    let preview = first_message.as_ref().map(|_| match &record {
        Some(record) => build_message_notification_body(record, false),
        None => tr!("Original message was deleted"),
    });
    let first_message = first_message.flatten();
    let show_spoilers = shows_spoilers(post.id);
    let media = first_media(first_message.as_deref(), post.id, show_spoilers);
    let shown: Vec<_> = first_message.iter().filter(|_| grid && media.is_some() && is_media_channel(&forum)).flat_map(|message| {
        let is_shown = |file: &&wire::Attachment| {
            is_visual_attachment(file, show_spoilers) && slots::FULL_VIEW_LABEL.call((*file).clone()).is_some()
        };
        message.attachments.value().into_iter().flatten().filter(is_shown).cloned()
    }).collect();
    let viewer_label = media.as_ref().filter(|media| shown.iter().any(|file| file.id == media.attachment.id));
    let viewer_label = viewer_label.and_then(|media| slots::FULL_VIEW_LABEL.call(media.attachment.clone()));
    let author = first_message.as_ref().and_then(|message| message.author.value()).map(|author| author.id).or(post.owner_id).and_then(|id| users().get_user(id));
    let author_name = author.map(|author| get_nickname(&author, forum.guild_id, Some(forum.id)));
    let unread = unread_messages(&post);
    let is_new = unread.is_none() && forum_read_state().is_new_post(&post);
    let is_open = navigation().thread_id() == Some(post.id);

    let size = Some(if grid { GRID_THUMBNAIL_SIZE } else { LIST_THUMBNAIL_SIZE });
    let sized = MediaProxyOptions { format: Some("webp"), width: size, height: size, ..Default::default() };
    let thumbnail = media.as_ref().map(|media| build_fit_inside_media_proxy_url(&media.src, sized));
    let near = use_near_viewport(NearViewportOptions { remember_key: thumbnail.clone(), ..Default::default() });
    let is_video = media.as_ref().is_some_and(|media| media.is_video);
    let picture = |flx: &'static str| jsx! {
        <img ref={near.node.clone()} src={thumbnail.clone().filter(|_| near.is_near_viewport)} alt="" className={styles::cardMediaImage}
            loading="lazy" draggable={false} data-flx={flx} />
    };
    let play = |size: u32, mark: &str| is_video.then(|| jsx! {
        <span className={styles::cardMediaPlay} data-flx={format!("forum.forum-post-card.card-media-play{mark}")}>
            <PlayIcon size={size} weight={Weight::Fill} data-flx={format!("forum.forum-post-card.play-icon{mark}")} />
        </span>
    });
    let large = grid.then(|| {
        let shown = if thumbnail.is_some() {
            picture("forum.forum-post-card.card-media-image")
        } else {
            jsx! {
                <div className={styles::cardMediaPlaceholder} data-flx="forum.forum-post-card.card-media-placeholder">
                    <ChatCircleIcon size={32} data-flx="forum.forum-post-card.chat-circle-icon" />
                </div>
            }
        };
        jsx! { <>{shown}{play(20, "")}</> }
    }).unwrap_or_default();
    let context_menu = with!((post) move |event: MouseEvent| open_forum_post_context_menu(&event, &post));
    let show_media = with!((post, record) move || {
        let (Some(message), Some(media)) = (&record, &media) else { return };
        let (message, attachments, first) = (message.clone(), shown.clone(), media.attachment.id);
        slots::OPEN_POST_MEDIA.call(PostMedia { post: post.clone(), message, attachments, first });
    });
    let open = with!((post) move |event: MouseEvent| open_thread_from_event(&post, event.shift_key()));
    let press = with!((post) move |event: KeyboardEvent| {
        if matches!(event.key().as_str(), "Enter" | " ") {
            event.prevent_default();
            open_thread_from_event(&post, event.shift_key());
        }
    });
    let (above, inside) = match viewer_label {
        Some(label) => (jsx! {
            <FocusRing offset={-2.0} data-flx="forum.forum-post-card.card-media.focus-ring">
                <button type="button" className={cx![styles::cardMedia, styles::cardMediaViewer]} aria-label={label}
                    onClick={show_media} onContextMenu={context_menu.clone()} data-flx="forum.forum-post-card.card-media.open-viewer.button">
                    {large}
                </button>
            </FocusRing>
        }, Node::Empty),
        None if grid => (Node::Empty, jsx! { <div className={styles::cardMedia} data-flx="forum.forum-post-card.card-media">{large}</div> }),
        None => (Node::Empty, Node::Empty),
    };
    jsx! {
        <div ref={card} className={cx![styles::card, (grid, styles::cardGrid), (unread.is_some(), styles::cardUnread), (is_open, styles::cardOpen)]}
            data-flx="forum.forum-post-card.card">
            {above}
            <FocusRing offset={-2.0} ringTarget={card} data-flx="forum.forum-post-card.focus-ring">
                <div role="button" tabIndex={0} className={styles::cardOpenTarget} aria-current={is_open.then_some("true")}
                    onMouseDown={prevent_shift_selection} onClick={open} onKeyDown={press} onContextMenu={context_menu}
                    data-flx="forum.forum-post-card.card.open">
                    {inside}
                    <div className={styles::cardBody} data-flx="forum.forum-post-card.card-body">
                        <div className={styles::cardMain} data-flx="forum.forum-post-card.card-main">
                            <div className={styles::cardText} data-flx="forum.forum-post-card.card-text">
                                <CardHeader forum={&forum} post={&post} isNew={is_new} />
                                <div className={styles::cardTitle} data-flx="forum.forum-post-card.card-title">{post.name.clone()}</div>
                                {preview.map(|preview| jsx! {
                                    <div className={styles::cardPreview} data-flx="forum.forum-post-card.card-preview">
                                        {author_name.map(|name| jsx! {
                                            <span className={styles::cardAuthor} data-flx="forum.forum-post-card.card-author">{format!("{name}: ")}</span>
                                        })}
                                        <span data-flx="forum.forum-post-card.preview-text">{preview}</span>
                                    </div>
                                })}
                            </div>
                            {(!grid && thumbnail.is_some()).then(|| jsx! {
                                <div className={styles::cardThumb} data-flx="forum.forum-post-card.card-thumb">
                                    {picture("forum.forum-post-card.card-media-image--2")}
                                    {play(16, "--2")}
                                </div>
                            })}
                        </div>
                        <CardFooter forum={&forum} post={&post} message={first_message} unread={unread} />
                    </div>
                </div>
            </FocusRing>
        </div>
    }
}
