// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/components/ForumToolbar.tsx

use super::can_create_post;
use super::forum_post_list::get_forum_post_list_view;
use super::forum_tag_pill::ForumTagPill;
use base::constants::thread_constants::{forum_layout_types, forum_sort_order_types, THREAD_SEARCH_NAME_MAX_LENGTH};
use base::{texts, tr, wire, Str};
use css::Forum as styles;
use icons::{CaretDownIcon, MagnifyingGlassIcon, PlusIcon, SortAscendingIcon, Weight, XIcon};
use state::forum::forum_channel_utils::is_media_channel;
use state::{forum_posts, Channel};
use std::rc::Rc;
use ui::button::{Button, ButtonVariant};
use ui::keybind_hint::{KeyCombo, KeybindHint};
use ui::radio_group::{OptionAlign, RadioGroup, RadioOption};
use ui_base::floating::Placement;
use ui_base::focus_ring::FocusRing;
use ui_base::popover::{Popout, PopoutRender};
use ui_base::theme::rem_from_px;
use view::prelude::*;

/// The names of the choices are their numbers.
fn number(value: &Str) -> u32 {
    value.parse().unwrap_or_default()
}

#[component]
fn ForumSortViewPanel(forum: Rc<Channel>) -> Node {
    let choice = |value: u32, name: Str| RadioOption::new(value.to_string(), name);
    let orders = vec![
        choice(forum_sort_order_types::LATEST_ACTIVITY, tr!("Recently active")),
        choice(forum_sort_order_types::CREATION_TIME, tr!("Date posted")),
    ];
    let layouts = vec![choice(forum_layout_types::LIST, tr!("List")), choice(forum_layout_types::GRID, tr!("Gallery"))];
    let sort = with!((forum) move |value: Str| forum_posts().set_sort_order(&forum, number(&value)));
    let view = with!((forum) move |value: Str| forum_posts().set_layout(&forum, number(&value)));
    let order = Str::from(forum_posts().get_sort_order(&forum).to_string());
    let layout = Str::from(forum_posts().get_layout(&forum).to_string());
    jsx! {
        <div className={styles::sortPanel} data-flx="forum.forum-toolbar.sort-panel">
            <section className={styles::sortSection} data-flx="forum.forum-toolbar.sort-panel.sort">
                <h3 className={styles::sortHeading} data-flx="forum.forum-toolbar.sort-panel.sort-heading">{tr!("Sort by")}</h3>
                <RadioGroup aria-label={tr!("Sort by")} optionAlign={OptionAlign::Center} value={Some(order)} onChange={sort} options={orders} />
            </section>
            {(!is_media_channel(&forum)).then(|| jsx! {
                <section className={styles::sortSection} data-flx="forum.forum-toolbar.sort-panel.view">
                    <h3 className={styles::sortHeading} data-flx="forum.forum-toolbar.sort-panel.view-heading">{tr!("View as")}</h3>
                    <RadioGroup aria-label={tr!("View as")} optionAlign={OptionAlign::Center} value={Some(layout)} onChange={view} options={layouts} />
                </section>
            })}
        </div>
    }
}

#[component]
fn TagFilterRow(forum: Rc<Channel>) -> Node {
    let selected = forum_posts().get_tag_filter(forum.id);
    let pill = |tag: &wire::ForumTag| {
        let id = tag.id;
        let toggle = with!((forum) move || forum_posts().toggle_tag(&forum, id));
        jsx! { <ForumTagPill key={id.to_string()} tag={tag} selected={selected.contains(&id)} onClick={toggle} /> }
    };
    let clear = with!((forum) move || forum_posts().set_tag_filter(&forum, &[]));
    jsx! {
        <div className={styles::tagRow} role="group" aria-label={tr!("Tags")} data-flx="forum.forum-toolbar.tag-filter-row.tag-row">
            {forum.available_tags().iter().map(pill).collect::<Vec<_>>()}
            {(!selected.is_empty()).then(|| jsx! {
                <FocusRing offset={-2.0} data-flx="forum.forum-toolbar.tag-filter-row.clear.focus-ring">
                    <button type="button" className={styles::tagClear} onClick={clear} data-flx="forum.forum-toolbar.tag-filter-row.button.set-tag-filter">
                        <XIcon size={rem_from_px(12.0)} weight={Weight::Bold} data-flx="forum.forum-toolbar.tag-filter-row.clear-icon" />
                        {tr!("Clear")}
                    </button>
                </FocusRing>
            })}
        </div>
    }
}

#[component]
fn SearchStatus(forum: Rc<Channel>) -> Node {
    let view = get_forum_post_list_view(&forum);
    let text = match view.current.len() {
        _ if !view.list.loaded || view.list.loading || view.list.indexing => tr!("Searching…"),
        0 => tr!("No matching posts"),
        count => tr!("{count, plural, one {# matching post} other {# matching posts}}", count = count),
    };
    text.into_node()
}

/// Below the field while something is searched for.
#[component]
fn SearchFooter(forum: Rc<Channel>, status_id: Str, can_post: bool) -> Node {
    let clear = with!((forum) move || forum_posts().set_query(&forum, ""));
    jsx! {
        <div className={styles::entryFooter} data-flx="forum.forum-toolbar.entry-footer">
            <span className={styles::entryStatus} id={status_id} role="status" data-flx="forum.forum-toolbar.entry-status">
                <SearchStatus forum={forum} />
                <FocusRing offset={-2.0} data-flx="forum.forum-toolbar.entry-clear.focus-ring">
                    <button type="button" className={styles::entryLink} onClick={clear} data-flx="forum.forum-toolbar.entry-clear.set-query">
                        {tr!("Clear")}
                    </button>
                </FocusRing>
            </span>
            {can_post.then(|| jsx! {
                <span className={styles::entryHint} data-flx="forum.forum-toolbar.entry-hint">
                    <KeybindHint combo={KeyCombo { key: "Enter".into(), shift: true, ..Default::default() }} />
                    {tr!("to create a post")}
                </span>
            })}
        </div>
    }
}

/// The field that both searches and, with Shift and Enter, begins a post.
#[component]
pub fn ForumSearchCard(forum: Rc<Channel>, on_new_post: Callback<Str>) -> Node {
    let query = forum_posts().get_query(forum.id);
    let is_searching = !query.trim().is_empty();
    let can_post = can_create_post(&forum);
    let status_id = Str::from(format!("{}-forum-search-status", forum.id));
    let press = with!((query, on_new_post) move |event: KeyboardEvent| {
        if event.key() == "Enter" && event.shift_key() && can_post {
            event.prevent_default();
            on_new_post.call(query.clone());
        }
    });
    let type_query = with!((forum) move |event: AnyEvent| forum_posts().set_query(&forum, event.value()));
    let clear = with!((forum) move || forum_posts().set_query(&forum, ""));
    let field = if forum_posts().search_unavailable() {
        jsx! { <span className={styles::entrySpacer} data-flx="forum.forum-toolbar.entry-spacer" /> }
    } else {
        jsx! {
            <>
                <MagnifyingGlassIcon size={rem_from_px(18.0)} weight={Weight::Bold} className={styles::entryIcon} aria-hidden={true}
                    data-flx="forum.forum-toolbar.magnifying-glass-icon" />
                <input
                    type="text"
                    className={styles::entryInput}
                    value={query.clone()}
                    maxLength={THREAD_SEARCH_NAME_MAX_LENGTH}
                    onChange={type_query}
                    onKeyDown={press}
                    placeholder={if can_post { tr!("Search or create a post…") } else { tr!("Search posts") }}
                    aria-label={tr!("Search posts")}
                    aria-describedby={is_searching.then(|| status_id.clone())}
                    autoComplete="off"
                    data-flx="forum.forum-toolbar.search-input.set-query"
                />
            </>
        }
    };
    let plus = jsx! { <PlusIcon size={rem_from_px(16.0)} weight={Weight::Bold} data-flx="forum.forum-toolbar.plus-icon" /> };
    jsx! {
        <div className={styles::entryCard} data-flx="forum.forum-toolbar.entry-card">
            <div className={styles::entryRow} data-flx="forum.forum-toolbar.entry-row">
                {field}
                {is_searching.then(|| jsx! {
                    <FocusRing offset={-2.0} data-flx="forum.forum-toolbar.focus-ring">
                        <button type="button" className={styles::clearButton} onClick={clear} aria-label={tr!(texts::CLEAR_SEARCH)}
                            data-flx="forum.forum-toolbar.icon-button.set-query">
                            <XIcon size={rem_from_px(14.0)} weight={Weight::Bold} data-flx="forum.forum-toolbar.x-icon" />
                        </button>
                    </FocusRing>
                })}
                {can_post.then(|| jsx! {
                    <Button small={true} fitContent={true} leftIcon={plus} onClick={move || on_new_post.call(query.clone())}
                        data-flx="forum.forum-toolbar.button.new-post">
                        {tr!("New post")}
                    </Button>
                })}
            </div>
            {is_searching.then(|| jsx! { <SearchFooter forum={&forum} statusId={status_id} canPost={can_post} /> })}
        </div>
    }
}

#[component]
pub fn ForumFilterRow(forum: Rc<Channel>) -> Node {
    let render = with!((forum) move |_: PopoutRender| jsx! { <ForumSortViewPanel forum={&forum} /> });
    let sign = jsx! { <SortAscendingIcon size={rem_from_px(16.0)} weight={Weight::Bold} data-flx="forum.forum-toolbar.sort-ascending-icon" /> };
    let caret = jsx! { <CaretDownIcon size={rem_from_px(12.0)} weight={Weight::Bold} data-flx="forum.forum-toolbar.caret-down-icon" /> };
    jsx! {
        <div className={styles::filterRow} data-flx="forum.forum-toolbar.filter-row">
            <Popout position={Placement::BOTTOM_START} render={render}>
                <Button variant={ButtonVariant::Secondary} small={true} fitContent={true} leftIcon={sign} rightIcon={caret}
                    className={styles::filterPill} aria-haspopup="menu" data-flx="forum.forum-toolbar.button.sort-menu">
                    {tr!("Sort & view")}
                </Button>
            </Popout>
            {(!forum.available_tags().is_empty()).then(|| jsx! {
                <>
                    <span className={styles::filterDivider} aria-hidden={true} data-flx="forum.forum-toolbar.filter-divider" />
                    <TagFilterRow forum={&forum} />
                </>
            })}
        </div>
    }
}
