// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_search_results/SearchResultsHeader.tsx and SearchResultsStateViews.tsx

use super::run_search::{get_sort_mode_options, sort_icon};
use crate::rules::channel_search::{SearchState, SortMode};
use crate::rules::search_scope_options::scope_icon;
use crate::rules::search_utils::Scope;
use base::{tr, Str};
use css::ChannelSearchResults as styles;
use icons::{CircleNotchIcon, Icon, IconRef, MagnifyingGlassIcon, WarningCircleIcon, Weight};
use ui::button::{Button, ButtonVariant};
use ui::components::spinner::{Spinner, SpinnerSize};
use view::prelude::*;

pub fn results_header(
    found: &SearchState,
    scope: (Scope, Str),
    sort_mode: SortMode,
    on_scope_menu_open: impl Fn(MouseEvent) + 'static,
    on_sort_menu_open: impl Fn(MouseEvent) + 'static,
) -> Node {
    let title = match found {
        SearchState::Success(found) => tr!("{total, plural, one {# result} other {# results}}", total = found.total),
        SearchState::Indexing(_) => tr!("Indexing"),
        SearchState::Loading => tr!("Searching"),
        SearchState::Idle | SearchState::Error(_) => tr!("Search results"),
    };
    let show_spinner = matches!(found, SearchState::Loading | SearchState::Indexing(_));
    let (scope, scope_label) = scope;
    let sort_label = get_sort_mode_options().into_iter().find(|(mode, _)| *mode == sort_mode).map(|(_, label)| label);
    let icon = |icon: IconRef, flx: &'static str| jsx! { <Icon icon={icon} size={18} weight={Weight::Bold} data-flx={flx} /> };
    jsx! {
        <div className={styles::header} data-flx="channel.channel-search-results.render-header.header">
            <div className={styles::headerLoading} data-flx="channel.channel-search-results.render-header.header-loading">
                {show_spinner.then(|| jsx! { <Spinner size={SpinnerSize::Small} /> })}
                <h2 className={styles::headerTitle} role="status" aria-live="polite" aria-atomic="true"
                    data-flx="channel.channel-search-results.render-header.header-title">
                    {title}
                </h2>
            </div>
            {(!show_spinner).then(|| jsx! {
                <div className={styles::headerActions} data-flx="channel.channel-search-results.render-header.header-actions">
                    <Button variant={ButtonVariant::Secondary} square compact fitContent className={styles::scopeButton}
                        icon={icon(scope_icon(scope), "channel.channel-search-results.render-scope-icon.icon-component")} onClick={on_scope_menu_open}
                        aria-label={tr!("Search scope: {label}", label = scope_label)}
                        data-flx="channel.channel-search-results.render-header.scope-button.scope-menu-open" />
                    <Button variant={ButtonVariant::Secondary} square compact fitContent className={styles::sortButton}
                        icon={icon(sort_icon(sort_mode), "channel.channel-search-results.render-sort-icon.icon-component")} onClick={on_sort_menu_open}
                        aria-label={tr!("Sort mode: {label}", label = sort_label.unwrap_or_default())}
                        data-flx="channel.channel-search-results.render-header.sort-button.sort-menu-open" />
                </div>
            })}
        </div>
    }
}

pub fn indexing_state() -> Node {
    jsx! {
        <div className={styles::loadingState} data-flx="channel.channel-search-results.render-content.loading-state">
            <CircleNotchIcon className={styles::loadingIcon} data-flx="channel.channel-search-results.render-content.loading-icon" />
            <div className={styles::loadingContent} data-flx="channel.channel-search-results.render-content.loading-content">
                <h3 className={styles::loadingHeading} data-flx="channel.channel-search-results.render-content.loading-heading">
                    {tr!("Indexing channel")}
                </h3>
                <p className={styles::loadingText} data-flx="channel.channel-search-results.render-content.loading-text">
                    {tr!("We're indexing this channel for the first time. This may take a moment. Results will appear here when ready.")}
                </p>
            </div>
        </div>
    }
}

pub fn error_state(error: &Str, on_retry: impl Fn() + 'static) -> Node {
    jsx! {
        <div className={styles::errorState} data-flx="channel.channel-search-results.render-content.error-state">
            <div className={styles::errorContent} data-flx="channel.channel-search-results.render-content.error-content">
                <h3 className={styles::errorHeading} data-flx="channel.channel-search-results.render-content.error-heading">
                    {tr!("Error")}
                </h3>
                <p className={styles::errorText} data-flx="channel.channel-search-results.render-content.error-text">{error}</p>
                <Button variant={ButtonVariant::Secondary} small onClick={on_retry}
                    data-flx="channel.channel-search-results.render-content.button.perform-search">
                    {tr!("Try again")}
                </Button>
            </div>
        </div>
    }
}

pub fn empty_state() -> Node {
    jsx! {
        <div className={styles::emptyState} data-flx="channel.channel-search-results.render-content.empty-state">
            <div className={styles::emptyStateContent} data-flx="channel.channel-search-results.render-content.empty-state-content">
                <MagnifyingGlassIcon className={styles::emptyStateIcon}
                    data-flx="channel.channel-search-results.render-content.empty-state-icon" />
                <div className={styles::emptyStateTextWrapper}
                    data-flx="channel.channel-search-results.render-content.empty-state-text-wrapper">
                    <h3 className={styles::emptyStateHeading}
                        data-flx="channel.channel-search-results.render-content.empty-state-heading">
                        {tr!("No results")}
                    </h3>
                    <p className={styles::emptyStateText} data-flx="channel.channel-search-results.render-content.empty-state-text">
                        {tr!("Try a different search query.")}
                    </p>
                </div>
            </div>
        </div>
    }
}

pub fn unapplied_query_state(query: &Str) -> Node {
    jsx! {
        <div className={styles::emptyState} data-flx="channel.channel-search-results.render-content.unapplied-state">
            <div className={styles::emptyStateContent}
                data-flx="channel.channel-search-results.render-content.unapplied-state-content">
                <WarningCircleIcon className={styles::emptyStateIcon}
                    data-flx="channel.channel-search-results.render-content.unapplied-state-icon" />
                <div className={styles::emptyStateTextWrapper}
                    data-flx="channel.channel-search-results.render-content.unapplied-state-text-wrapper">
                    <h3 className={styles::emptyStateHeading} role="status" aria-live="polite"
                        data-flx="channel.channel-search-results.render-content.unapplied-state-heading">
                        {tr!("Nothing to search for")}
                    </h3>
                    <p className={styles::emptyStateText}
                        data-flx="channel.channel-search-results.render-content.unapplied-state-text">
                        {tr!("No part of {query} could be applied. Fix the underlined value or add something to search for.", query = query)}
                    </p>
                </div>
            </div>
        </div>
    }
}
