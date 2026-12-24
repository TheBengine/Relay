// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/components/ForumChannelView.tsx

use super::forum_post_card::ForumPostCard;
use super::forum_post_composer::ForumPostComposer;
use super::forum_post_drafts::forum_post_drafts;
use super::forum_post_list::{get_forum_post_list_view, use_forum_viewing, use_post_data_prefetch};
use super::forum_toolbar::{ForumFilterRow, ForumSearchCard};
use crate::threads::channel_icon;
use base::constants::thread_constants::{forum_layout_types, THREAD_NAME_MAX_LENGTH, THREAD_SEARCH_MAX_LIMIT};
use base::text::utf16_truncate;
use base::{texts, tr, Str};
use css::{Forum as styles, Markup as markup_styles};
use icons::{CaretDownIcon, CaretUpIcon, InfoIcon, Weight};
use markdown::{MarkdownContext, MarkdownOptions, SafeMarkdown};
use shared::skeleton::{line, Emphasis};
use state::forum::forum_posts::ForumListKind;
use state::slots::{self, ChannelHeader};
use state::{forum_posts, Channel};
use std::rc::Rc;
use ui::button::{Button, ButtonVariant};
use ui::components::spinner::{Spinner, SpinnerSize};
use ui_base::focus_ring::FocusRing;
use view::prelude::*;

const SKELETON_CARD_COUNT: u32 = 3;

#[component]
fn ForumGuidelines(forum: Rc<Channel>) -> Node {
    let expanded = use_state(|| false);
    let Some(topic) = forum.topic.clone().filter(|topic| !topic.is_empty()) else { return Node::Empty };
    let is_expanded = expanded.get();
    let caret = if is_expanded {
        jsx! { <CaretUpIcon size={16} weight={Weight::Bold} data-flx="forum.forum-channel-view.forum-guidelines.caret-up-icon" /> }
    } else {
        jsx! { <CaretDownIcon size={16} weight={Weight::Bold} data-flx="forum.forum-channel-view.forum-guidelines.caret-down-icon" /> }
    };
    let options = MarkdownOptions { channel_id: Some(forum.id), ..MarkdownOptions::of(MarkdownContext::StandardWithoutJumbo) };
    jsx! {
        <div className={styles::guidelines} data-flx="forum.forum-channel-view.forum-guidelines.guidelines">
            <FocusRing offset={-2.0} data-flx="forum.forum-channel-view.forum-guidelines.focus-ring">
                <button
                    type="button"
                    className={styles::guidelinesToggle}
                    onClick={move || expanded.set(!is_expanded)}
                    aria-expanded={is_expanded}
                    aria-label={if is_expanded { tr!("Hide guidelines") } else { tr!("Show guidelines") }}
                    data-flx="forum.forum-channel-view.forum-guidelines.guidelines-toggle.set-expanded.button"
                >
                    <InfoIcon size={18} data-flx="forum.forum-channel-view.forum-guidelines.info-icon" />
                    <span className={styles::guidelinesTitle} data-flx="forum.forum-channel-view.forum-guidelines.guidelines-title">
                        {tr!("Post guidelines")}
                    </span>
                    {caret}
                </button>
            </FocusRing>
            {is_expanded.then(|| jsx! {
                <div className={styles::guidelinesBody} data-flx="forum.forum-channel-view.forum-guidelines.guidelines-body">
                    <div className={markup_styles::markup} data-flx="forum.forum-channel-view.forum-guidelines.markup">
                        <SafeMarkdown content={topic} options={options} />
                    </div>
                </div>
            })}
        </div>
    }
}

fn empty_state(forum: &Channel, searching: bool) -> Node {
    let (title, hint) = if searching {
        (tr!("No posts match your search"), tr!("Try different words or clear the tag filter."))
    } else {
        (tr!("There are no posts yet"), tr!("Be the first to start a conversation here."))
    };
    jsx! {
        <div className={styles::empty} data-flx="forum.forum-channel-view.forum-empty-state.empty">
            {channel_icon(forum, styles::emptyIcon, "forum.forum-channel-view.forum-empty-state.chats-teardrop-icon")}
            <span className={styles::emptyTitle} data-flx="forum.forum-channel-view.forum-empty-state.empty-title">{title}</span>
            <span data-flx="forum.forum-channel-view.forum-empty-state.span">{hint}</span>
        </div>
    }
}

fn skeletons(grid: bool) -> Node {
    let card = |index: u32| jsx! {
        <div key={index.to_string()} className={styles::skeletonCard} data-flx="forum.forum-channel-view.forum-post-skeletons.card">
            {line("40%", "1rem", Emphasis::Default, "")}
            {line("80%", "0.75rem", Emphasis::Default, "")}
            {line("25%", "0.75rem", Emphasis::Default, "")}
        </div>
    };
    jsx! {
        <div className={cx![styles::postList, (grid, styles::postGrid)]} aria-hidden={true}
            data-flx="forum.forum-channel-view.forum-post-skeletons.post-list">
            {(0..SKELETON_CARD_COUNT).map(card).collect::<Vec<_>>()}
        </div>
    }
}

fn post_cards(forum: &Rc<Channel>, posts: Vec<Rc<Channel>>, grid: bool) -> Node {
    let card = |post: Rc<Channel>| jsx! { <ForumPostCard key={post.id.to_string()} forum={forum} post={&post} grid={grid} /> };
    jsx! {
        <div className={cx![styles::postList, (grid, styles::postGrid)]} data-flx="forum.forum-channel-view.post-cards.post-list">
            {posts.into_iter().map(card).collect::<Vec<_>>()}
        </div>
    }
}

#[component]
fn ForumPostList(forum: Rc<Channel>) -> Node {
    let view = get_forum_post_list_view(&forum);
    let grid = forum_posts().get_layout(&forum) == forum_layout_types::GRID;
    use_post_data_prefetch(&forum, view.current.iter().chain(&view.archived).map(|post| post.id).collect());
    let (searching, list) = (view.searching, &view.list);
    let kind = if searching { ForumListKind::Search } else { ForumListKind::Archived };
    let settled = !list.loading && !list.indexing;
    let needs_first_page = !searching && !list.loaded && settled && !list.failed;
    let is_full = view.current.len() >= THREAD_SEARCH_MAX_LIMIT as usize;
    use_effect((forum.clone(), needs_first_page, view.current.len()), with!((forum) move || {
        if needs_first_page && !is_full {
            forum_posts().load_more(&forum, ForumListKind::Archived);
        }
    }));
    let is_search_pending = searching && (!list.loaded || list.loading) && !list.indexing && !list.failed;
    if is_search_pending && view.current.is_empty() {
        return skeletons(grid);
    }
    let is_empty = view.current.is_empty() && view.archived.is_empty();
    let has_more = settled && !list.failed && if list.loaded { list.has_more } else { needs_first_page && is_full };
    let load_more = with!((forum) move || forum_posts().load_more(&forum, kind));
    let retry = with!((forum) move || forum_posts().retry(&forum, kind));
    jsx! {
        <>
            {(!view.current.is_empty()).then(|| post_cards(&forum, view.current.clone(), grid))}
            {(!view.archived.is_empty()).then(|| jsx! {
                <>
                    <div className={styles::sectionTitle} data-flx="forum.forum-channel-view.forum-post-list.section-title">{tr!("Older posts")}</div>
                    {post_cards(&forum, view.archived.clone(), grid)}
                </>
            })}
            {(is_empty && settled && list.loaded).then(|| empty_state(&forum, searching))}
            {list.indexing.then(|| jsx! {
                <div className={styles::notice} role="status" data-flx="forum.forum-channel-view.forum-post-list.notice">
                    <Spinner size={SpinnerSize::Small} />
                    <span data-flx="forum.forum-channel-view.forum-post-list.span">{tr!(texts::SEARCH_INDEXING)}</span>
                </div>
            })}
            {list.loading.then(|| jsx! {
                <div className={styles::notice} data-flx="forum.forum-channel-view.forum-post-list.notice--2">
                    <Spinner size={SpinnerSize::Small} />
                </div>
            })}
            {list.failed.then(|| jsx! {
                <div className={styles::notice} role="alert" data-flx="forum.forum-channel-view.forum-post-list.notice--3">
                    <span data-flx="forum.forum-channel-view.forum-post-list.span--2">{tr!("Couldn't load posts. Try again later.")}</span>
                    <Button small={true} variant={ButtonVariant::Secondary} onClick={retry} data-flx="forum.forum-channel-view.forum-post-list.button.retry">
                        {tr!(texts::RETRY_SEARCH)}
                    </Button>
                </div>
            })}
            {has_more.then(|| jsx! {
                <div className={styles::notice} data-flx="forum.forum-channel-view.forum-post-list.notice--4">
                    <Button small={true} variant={ButtonVariant::Secondary} onClick={load_more} data-flx="forum.forum-channel-view.forum-post-list.button.load-more">
                        {tr!("Load older posts")}
                    </Button>
                </div>
            })}
        </>
    }
}

/// The page of a forum or a media channel.
#[component]
pub fn ForumChannelView(forum: Rc<Channel>) -> Node {
    let forum_id = forum.id;
    use_forum_viewing(forum_id);
    let new_post = move |title: Str| {
        forum_post_drafts().open(forum_id, utf16_truncate(title.trim(), THREAD_NAME_MAX_LENGTH as usize).to_owned().into());
    };
    let entry = if forum_post_drafts().get(forum_id).is_none() {
        jsx! { <><ForumSearchCard forum={&forum} onNewPost={new_post} /><ForumFilterRow forum={&forum} /></> }
    } else {
        jsx! { <ForumPostComposer key={forum_id.to_string()} forum={&forum} onClose={move || forum_post_drafts().close(forum_id)} /> }
    };
    let header = ChannelHeader { channel: Some(forum.clone()), hide_pins: true, ..Default::default() };
    jsx! {
        <div className={styles::view} data-flx="forum.forum-channel-view.view">
            {slots::CHANNEL_HEADER.call(header)}
            <div className={styles::scroller} data-flx="forum.forum-channel-view.scroller">
                <div className={styles::content} data-flx="forum.forum-channel-view.content">
                    <ForumGuidelines forum={&forum} />
                    {entry}
                    <ForumPostList forum={&forum} />
                </div>
            </div>
        </div>
    }
}
