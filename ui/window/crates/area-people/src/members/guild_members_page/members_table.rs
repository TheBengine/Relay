// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/guild_members_page/MembersTableToolbar.tsx, MembersTableHeaderRow.tsx, MembersTableProgressSlot.tsx,
// MembersTableEmptyState.tsx and MembersTableFooter.tsx

use super::search_api::{MAX_VISIBLE_PAGES, PAGE_SIZE_OPTIONS};
use base::{texts, tr};
use css::GuildMembersPage as styles;
use icons::{FunnelIcon, MagnifyingGlassIcon};
use ui::combobox::{Combobox, ComboboxOption};
use ui::components::form::Input;
use ui::components::pagination::Pagination;
use ui::Trans;
use ui_base::motion::{self, Ease, Transition};
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[component]
pub fn MembersTableToolbar(
    displayed_count: usize,
    total_count: u32,
    show_footer: bool,
    input_value: Str,
    on_input_change: Callback<String>,
    indexing: bool,
) -> Node {
    let search = jsx! {
        <MagnifyingGlassIcon size={rem_from_px(16)} weight="bold"
            data-flx="channel.guild-members-page.members-table-view.magnifying-glass-icon" />
    };
    jsx! {
        <div className={styles::toolbar} data-flx="channel.guild-members-page.members-table-view.toolbar">
            <div className={styles::toolbarLeft} data-flx="channel.guild-members-page.members-table-view.toolbar-left">
                <h2 className={styles::toolbarTitle} data-flx="channel.guild-members-page.members-table-view.toolbar-title">
                    <Trans>"Members"</Trans>
                </h2>
                {show_footer.then(|| jsx! {
                    <span className={styles::toolbarSubtitle} data-flx="channel.guild-members-page.members-table-view.toolbar-subtitle">
                        {tr!(
                            "Showing {displayedCount, number} of {totalCount, plural, one {# total member} other {# total members}}",
                            displayedCount = displayed_count,
                            totalCount = total_count
                        )}
                    </span>
                })}
            </div>
            <div className={styles::toolbarRight} data-flx="channel.guild-members-page.members-table-view.toolbar-right">
                <Input type="text" placeholder={tr!("Search by name")} value={input_value}
                    onChange={move |event: AnyEvent| on_input_change.call(event.value())} disabled={indexing} leftIcon={search}
                    className={styles::searchInput}
                    data-flx="channel.guild-members-page.members-table-view.search-input.input-change.text" />
            </div>
        </div>
    }
}

#[component]
pub fn MembersTableHeaderRow(roles_active: bool, on_roles_filter_open: Callback<MouseEvent>) -> Node {
    jsx! {
        <div className={styles::tableHead} role="rowgroup" data-flx="channel.guild-members-page.members-table-view.table-head">
            <div className={styles::tableHeadRow} role="row" tabIndex={0} data-flx="channel.guild-members-page.members-table-view.table-head-row">
                <div className={cx![styles::headerCell, styles::nameColumn]} role="columnheader" tabIndex={0}
                    data-flx="channel.guild-members-page.members-table-view.header-cell">
                    <Trans>"Name"</Trans>
                </div>
                <div className={cx![styles::headerCell, styles::rolesColumn]} role="columnheader" tabIndex={0}
                    data-flx="channel.guild-members-page.members-table-view.header-cell--5">
                    <div className={styles::thContent} data-flx="channel.guild-members-page.members-table-view.th-content--4">
                        {tr!(texts::ROLES)}
                        <button
                            type="button"
                            className={cx![styles::filterButton, (roles_active, styles::filterButtonActive)]}
                            onClick={on_roles_filter_open}
                            aria-label={tr!("Filter by roles")}
                            aria-pressed={roles_active}
                            aria-haspopup="menu"
                            data-flx="channel.guild-members-page.members-table-view.filter-button.roles-filter-open"
                        >
                            <FunnelIcon size={rem_from_px(12)} weight={if roles_active { "fill" } else { "bold" }}
                                data-flx="channel.guild-members-page.members-table-view.funnel-icon--4" />
                        </button>
                    </div>
                </div>
                <div className={cx![styles::headerCell, styles::actionsColumn]} role="columnheader" tabIndex={0}
                    data-flx="channel.guild-members-page.members-table-view.header-cell--6" />
            </div>
        </div>
    }
}

#[component]
pub fn MembersTableProgressSlot(show: bool) -> Node {
    let transition = Transition::tween(1.4).repeat(f64::INFINITY).ease(Ease::EaseInOut);
    jsx! {
        <div className={cx![styles::progressSlot, (show, styles::progressSlotVisible)]} aria-hidden={true}
            data-flx="channel.guild-members-page.members-table-progress-slot.progress-slot">
            {show.then(|| jsx! {
                <div className={styles::progressTrack} data-flx="channel.guild-members-page.members-table-progress-slot.progress-track">
                    <motion::Div className={styles::progressBar} animate={ui_base::target! { "x" => ["-100%", "333%"] }}
                        transition={transition} data-flx="channel.guild-members-page.members-table-progress-slot.progress-bar" />
                </div>
            })}
        </div>
    }
}

#[component]
pub fn MembersTableEmptyState(is_error: bool) -> Node {
    jsx! {
        <div className={styles::emptyState} data-flx="channel.guild-members-page.members-table-empty-state.empty-state">
            <p className={styles::emptyStateText} data-flx="channel.guild-members-page.members-table-empty-state.empty-state-text">
                {if is_error {
                    jsx! { <Trans>"Something went wrong loading members. Try again later."</Trans> }
                } else {
                    jsx! { <Trans>"Nobody matches that search."</Trans> }
                }}
            </p>
        </div>
    }
}

#[component]
pub fn MembersTableFooter(
    page_size: u32,
    on_page_size_change: Callback<u32>,
    show_pagination: bool,
    current_page: u32,
    total_pages: u32,
    is_searching: bool,
    on_page_select: Callback<u32>,
) -> Node {
    jsx! {
        <div className={styles::footer} data-flx="channel.guild-members-page.members-table-view.footer">
            <div className={styles::footerLeft} data-flx="channel.guild-members-page.members-table-view.footer-left">
                <span className={styles::footerLabel} data-flx="channel.guild-members-page.members-table-view.footer-label">
                    <Trans>"Rows per page"</Trans>
                </span>
                <div className={styles::pageSizeSelect} data-flx="channel.guild-members-page.members-table-view.page-size-select">
                    <Combobox value={Some(page_size.to_string().into())}
                        options={PAGE_SIZE_OPTIONS.iter().map(|size| ComboboxOption::new(size.to_string(), size.to_string())).collect::<Vec<_>>()}
                        onChange={move |size: Option<Str>| {
                            if let Some(size) = size.and_then(|size| size.parse().ok()) {
                                on_page_size_change.call(size);
                            }
                        }}
                        data-flx="channel.guild-members-page.members-table-view.select.page-size-change" />
                </div>
            </div>
            {show_pagination.then(|| jsx! {
                <Pagination currentPage={current_page} visiblePageSlots={MAX_VISIBLE_PAGES} className={styles::paginationBar}
                    totalPages={total_pages} disabled={is_searching} onJumpToPage={on_page_select} />
            })}
        </div>
    }
}
