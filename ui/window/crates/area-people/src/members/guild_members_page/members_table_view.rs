// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/guild_members_page/MembersTableView.tsx, MembersTableBody.tsx and GuildMembersPageContextMenu.tsx

use super::member_table_row::MemberTableRow;
use super::members_table::*;
use super::roles_filter_menu_content::RolesFilterMenuContent;
use super::search_api::*;
use base::constants::guild_constants::guild_features;
use base::Id;
use css::GuildMembersPage as styles;
use state::slots::{self, MemberShown, MenuFor};
use state::user::user_profile_commands;
use state::{guild_members, guilds, users};
use std::cell::Cell;
use std::rc::Rc;
use ui::commands::context_menu_commands;
use ui::state::context_menu::ContextMenuConfig;
use ui_base::scroller::{use_scroller, Glide, Scrollbar, ScrollbarTrackMode, Scroller};
use ui_base::utils::Debounced;
use view::prelude::*;

/// The menu of one person, and what marks its row while it is open.
fn open_member_menu(guild: Id, open_for: State<Option<Id>>, (id, event): (Id, MouseEvent), from_button: bool) {
    let Some(user) = users().get_user(id) else { return };
    open_for.set(Some(id));
    let clear = move || open_for.set(None);
    let menu = move |on_close: Callback| {
        let on_close = Callback::new(move |()| {
            on_close.run();
            clear();
        });
        let about = MemberShown { user: user.clone(), guild, channel: None, member: None };
        slots::GUILD_MEMBER_CONTEXT_MENU.call(MenuFor { about, on_close })
    };
    let config = ContextMenuConfig { on_close: Some(Callback::new(move |()| clear())), ..Default::default() };
    if from_button {
        context_menu_commands::open_from_element_bottom_right(&event, menu, config);
    } else {
        context_menu_commands::open_from_event(&event, menu, config);
    }
}

#[component]
pub fn MembersTableView(guild_id: Id) -> Node {
    let guild = guilds().get_guild(guild_id);
    let search_query = use_state(String::new);
    let page_size = use_state(|| DEFAULT_PAGE_SIZE);
    let role_filter = use_state(Vec::<Id>::new);
    let active_menu_member_id = use_state(|| None::<Id>);
    let context_menu_member_id = use_state(|| None::<Id>);
    let search_members = use_state(Vec::<MemberDisplayData>::new);
    // Counts the answers, as each one is looked through anew.
    let answers = use_state(|| 0u32);
    let total_count = use_state(|| 0u32);
    let current_page = use_state(|| 1u32);
    let is_searching = use_state(|| false);
    let indexing = use_state(|| false);
    let initial_load_done = use_state(|| false);
    let search_error = use_state(|| false);
    let members_verified = use_state(|| false);
    let input_value = use_state(Str::default);
    // Set when its answer is no longer wanted.
    let search = use_ref(Rc::<Cell<bool>>::default);
    let last_filter = use_ref(|| None);
    let table_scroller = use_scroller();
    let filter = (search_query.get().trim().to_owned(), page_size.get(), role_filter.get());
    let total_pages = total_count.get().div_ceil(page_size.get()).max(1);
    let reset_table_scroll = move || table_scroller.scroll_to(0.0, Glide::JUMP);

    let perform_search = Callback::new(move |()| {
        let aborted = Rc::<Cell<bool>>::default();
        search.replace(aborted.clone()).set(true);
        is_searching.set(true);
        let (page, size) = (current_page.get(), page_size.get());
        let params = build_member_search_params(&search_query.get(), page, size, &role_filter.get());
        view::spawn(async move {
            let answer = search_guild_members(guild_id, &params).await;
            if aborted.get() {
                return;
            }
            rx::batch(|| {
                match answer {
                    Ok(answer) => {
                        search_error.set(false);
                        indexing.set(answer.indexing);
                        total_count.set(answer.total_result_count);
                        let found = answer.members.into_iter().map(|member| to_member_display_data(member, guild_id));
                        search_members.set(found.collect());
                        answers.update(|count| *count += 1);
                        let total_pages = answer.total_result_count.div_ceil(size).max(1);
                        if page > total_pages {
                            current_page.set(total_pages);
                        }
                    }
                    Err(error) => {
                        LOGGER.error(format!("Failed to search guild members: {error}"));
                        search_error.set(true);
                    }
                }
                initial_load_done.set(true);
                is_searching.set(false);
            });
        });
    });
    // The words count untrimmed here, as in the source.
    let asked = (current_page.get(), filter.clone(), search_query.get(), guild_id);
    use_effect(asked.clone(), with!((filter, perform_search) move || {
        if last_filter.with(|known| known.as_ref() != Some(&filter)) {
            last_filter.set(Some(filter));
            if current_page.get() != 1 {
                current_page.set(1);
                return;
            }
        }
        search_error.set(false);
        perform_search.run();
    }));
    use_effect((asked, indexing.get()), move || {
        indexing.get().then(|| Timer::every(INDEXING_POLL_INTERVAL_MS, move || perform_search.run()))
    });
    use_effect((answers.get(), guild_id), move || {
        let ids: Vec<Id> = search_members.with(|members| members.iter().map(|member| member.user_id).collect());
        members_verified.set(ids.is_empty());
        let gone = Rc::<Cell<bool>>::default();
        if !ids.is_empty() {
            let gone = gone.clone();
            view::spawn(async move {
                if let Err(error) = guild_members().ensure_members_loaded(guild_id, &ids).await {
                    LOGGER.error(format!("Failed to fetch guild members: {error}"));
                }
                if !gone.get() {
                    members_verified.set(true);
                }
            });
        }
        move || gone.set(true)
    });
    let debounced_set_query = use_memo((), || Debounced::new(SEARCH_DEBOUNCE_MS, move |query: String| search_query.set(query)));
    use_effect((), with!((debounced_set_query) move || move || {
        debounced_set_query.cancel();
        search.get().set(true);
    }));
    use_effect((current_page.get(), filter), move || reset_table_scroll());

    let handle_input_change = move |value: String| {
        input_value.set(value.clone().into());
        debounced_set_query.call(value);
    };
    let handle_page_size_change = move |value: u32| {
        reset_table_scroll();
        page_size.set(value);
        current_page.set(1);
    };
    let handle_page_select = move |page: u32| {
        if is_searching.get() || page == current_page.get() || page < 1 || page > total_pages {
            return;
        }
        reset_table_scroll();
        current_page.set(page);
    };
    let handle_roles_filter_open = move |event: MouseEvent| {
        let roles = guilds().get_guild_roles(guild_id, false);
        let menu = move || jsx! { <RolesFilterMenuContent roles={&roles} roleFilter={role_filter} /> };
        context_menu_commands::open_from_element_bottom_right(&event, menu, Default::default());
    };
    let handle_row_click = Callback::new(move |id: Id| {
        user_profile_commands::open_user_profile(id, Some(guild_id), false);
    });
    let handle_row_context_menu =
        Callback::new(move |asked: (Id, MouseEvent)| open_member_menu(guild_id, context_menu_member_id, asked, false));
    let handle_actions_click =
        Callback::new(move |asked: (Id, MouseEvent)| open_member_menu(guild_id, active_menu_member_id, asked, true));

    let Some(guild) = guild else { return Node::Empty };
    let displayed_members = search_members.with(|members| get_displayed_members(members, guild_id, members_verified.get()));
    let shown = get_members_table_state(MembersTableStateParams {
        is_busy: !initial_load_done.get() || !members_verified.get() || is_searching.get() || indexing.get(),
        search_error: search_error.get(),
        displayed_member_count: displayed_members.len(),
        total_pages,
        total_count: total_count.get(),
    });
    let hides_owner_crown = guild.has_feature(guild_features::HIDE_OWNER_CROWN);
    let body: Node = if shown.show_progress {
        Node::Empty
    } else if shown.show_error || shown.show_empty_search {
        jsx! { <MembersTableEmptyState isError={shown.show_error} /> }
    } else {
        let rows = displayed_members.iter().map(|data| jsx! {
            <MemberTableRow
                key={data.user_id}
                data={data}
                guildId={guild_id}
                isOwner={guild.owner_id == data.user_id && !hides_owner_crown}
                activeMenuMemberId={active_menu_member_id.get()}
                contextMenuMemberId={context_menu_member_id.get()}
                onActionsClick={&handle_actions_click}
                onContextMenu={&handle_row_context_menu}
                onRowClick={&handle_row_click}
            />
        });
        Node::fragment(rows.collect())
    };
    jsx! {
        <div className={styles::pageContainer} data-flx="channel.guild-members-page.members-table-view.page-container">
            <div className={styles::content} data-flx="channel.guild-members-page.members-table-view.content">
                <MembersTableToolbar
                    displayedCount={displayed_members.len()}
                    totalCount={total_count.get()}
                    showFooter={shown.show_footer}
                    inputValue={input_value.get()}
                    onInputChange={handle_input_change}
                    indexing={indexing.get()}
                />
                <div className={styles::tableWrapper} data-flx="channel.guild-members-page.members-table-view.table-wrapper">
                    <div className={styles::tableViewport} data-flx="channel.guild-members-page.members-table-view.table-viewport">
                        <div
                            className={styles::tableSurface}
                            style={style! { "--guild-members-columns" => "minmax(15rem, 2fr) minmax(10rem, 1fr) 3rem" }}
                            role="table"
                            aria-colcount={3}
                            data-flx="channel.guild-members-page.members-table-view.table-surface"
                        >
                            <MembersTableHeaderRow rolesActive={role_filter.with(|roles| !roles.is_empty())}
                                onRolesFilterOpen={handle_roles_filter_open} />
                            <MembersTableProgressSlot show={shown.show_progress} />
                            <Scroller
                                handle={table_scroller}
                                className={styles::tableScroller}
                                contentClassName={styles::tableScrollerContent}
                                fade={false}
                                scrollbar={Scrollbar::Thin}
                                scrollbarTrackMode={ScrollbarTrackMode::Reserve}
                                data-flx="channel.guild-members-page.members-table-view.table-scroller"
                            >
                                <div className={styles::tableBody} role="rowgroup"
                                    data-flx="channel.guild-members-page.members-table-body.table-body">
                                    {body}
                                </div>
                            </Scroller>
                        </div>
                    </div>
                    {shown.show_footer.then(|| jsx! {
                        <MembersTableFooter
                            pageSize={page_size.get()}
                            onPageSizeChange={handle_page_size_change}
                            showPagination={shown.show_pagination}
                            currentPage={current_page.get()}
                            totalPages={total_pages}
                            isSearching={is_searching.get()}
                            onPageSelect={handle_page_select}
                        />
                    })}
                </div>
            </div>
        </div>
    }
}
