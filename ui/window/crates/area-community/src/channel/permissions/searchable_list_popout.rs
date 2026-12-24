// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/popover/searchable_list_popout/SearchableListPopout.tsx

//! A search field over a list that the arrow keys go through. The owner does the searching.

use css::SearchableListPopout as styles;
use icons::{MagnifyingGlassIcon, Weight};
use ui::components::form::Input;
use ui::utils::ime_composition_utils::is_ime_composing;
use ui_base::scroller::Scroller;
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[derive(Clone, PartialEq)]
pub struct ListPopoutItem {
    pub id: Str,
    pub label: Str,
    pub content: Node,
    pub on_select: Callback,
}

#[derive(Clone, PartialEq)]
pub struct ListPopoutSection {
    pub id: &'static str,
    pub heading: Node,
    pub items: Vec<ListPopoutItem>,
}

/// Classes of the owner, put beside those of the list.
#[derive(Clone, Copy, PartialEq)]
pub struct ListPopoutClasses {
    pub popout: &'static str,
    pub search: &'static str,
    pub scroller: &'static str,
    pub section: &'static str,
    pub heading: &'static str,
    pub option: &'static str,
    pub empty: &'static str,
}

/// Goes round at both ends.
fn moved(active: Option<usize>, by: isize, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match active.map(|active| active as isize + by) {
        None => 0,
        Some(next) if next < 0 => last,
        Some(next) if next as usize > last => 0,
        Some(next) => next as usize,
    })
}

#[component]
pub fn SearchableListPopout(
    classes: ListPopoutClasses,
    list_label: Str,
    search_label: Str,
    placeholder: Str,
    no_results: Node,
    sections: Vec<ListPopoutSection>,
    query: State<Str>,
    on_request_close: Callback,
) -> Node {
    let place = use_ref(|| None::<HtmlElement>);
    let active = use_state(|| None::<usize>);
    let hovered = use_state(|| None::<Str>);
    let list_id = use_id();
    let options: Vec<ListPopoutItem> = sections.iter().flat_map(|section| section.items.iter().cloned()).collect();
    let count = options.len();
    let dom_id = |id: &str| format!("{list_id}-option-{id}");
    let current = active.get().and_then(|index| options.get(index)).cloned();
    let current_id = current.as_ref().map(|option| dom_id(&option.id));
    use_effect((), move || {
        view::next_frame(move || {
            let input = place.get().and_then(|place| place.query_selector("input").ok().flatten());
            if let Some(input) = input.and_then(|input| input.dyn_into::<web::HtmlInputElement>().ok()) {
                // Opens empty: selecting could only make the next key replace what was typed meanwhile.
                let _ = input.focus();
            }
        });
    });
    use_effect((count, active.get()), move || {
        if count == 0 {
            active.set(None);
        } else if active.get().is_none_or(|index| index >= count) {
            active.set(Some(0));
        }
    });
    use_effect(current_id.clone(), with!((current_id) move || {
        let found = current_id.and_then(|id| dom::document().get_element_by_id(&id));
        if let Some(option) = found {
            let how = web::ScrollIntoViewOptions::new();
            how.set_block(web::ScrollLogicalPosition::Nearest);
            option.scroll_into_view_with_scroll_into_view_options(&how);
        }
    }));
    let on_key_down = with!((current) move |event: KeyboardEvent| {
        if is_ime_composing(&event) {
            return;
        }
        let next = match event.key().as_str() {
            "ArrowDown" => moved(active.get(), 1, count),
            "ArrowUp" => moved(active.get(), -1, count),
            "PageDown" => moved(active.get(), 5, count),
            "PageUp" => moved(active.get(), -5, count),
            "Home" => (count > 0).then_some(0),
            "End" => count.checked_sub(1),
            "Enter" => {
                if let Some(current) = &current {
                    event.prevent_default();
                    current.on_select.run();
                }
                return;
            }
            "Escape" => {
                event.prevent_default();
                on_request_close.run();
                return;
            }
            _ => return,
        };
        event.prevent_default();
        active.set(next);
    });
    let option_row = |option: &ListPopoutItem| {
        let id = option.id.clone();
        let is_active = current.as_ref().is_some_and(|current| current.id == id) || hovered.get().as_ref() == Some(&id);
        jsx! {
            <button id={dom_id(&id)} key={&id} type="button" role="option" tabIndex={-1} aria-selected={false} aria-label={&option.label}
                className={cx![styles::option, (is_active, styles::optionActive), classes.option]}
                onMouseEnter={with!((id) move || hovered.set(Some(id.clone())))}
                onMouseLeave={move || if hovered.get().as_ref() == Some(&id) { hovered.set(None) }}
                onClick={option.on_select.clone()}
                data-flx="ui.popover.searchable-list-popout.searchable-list-popout.option.select.button">
                {option.content.clone()}
            </button>
        }
    };
    let shown: Vec<Node> = sections.iter().filter(|section| !section.items.is_empty()).map(|section| jsx! {
        <div className={cx![styles::section, classes.section]} key={section.id} data-flx="ui.popover.searchable-list-popout.searchable-list-popout.section">
            <div className={cx![styles::sectionHeading, classes.heading]}
                data-flx="ui.popover.searchable-list-popout.searchable-list-popout.section-heading">
                {section.heading.clone()}
            </div>
            {section.items.iter().map(option_row).collect::<Vec<_>>()}
        </div>
    }).collect();
    let content = match shown.is_empty() {
        true => jsx! {
            <div className={cx![styles::emptyState, classes.empty]} data-flx="ui.popover.searchable-list-popout.searchable-list-popout.empty-state">
                {no_results}
            </div>
        },
        false => shown.into_node(),
    };
    jsx! {
        <div className={cx![styles::popout, classes.popout]} data-flx="ui.popover.searchable-list-popout.searchable-list-popout.popout">
            <div ref={place} className={cx![styles::search, classes.search]} data-flx="ui.popover.searchable-list-popout.searchable-list-popout.search">
                <Input autoFocus type="text" placeholder={placeholder} value={query.get()}
                    onChange={move |event: AnyEvent| {
                        query.set(event.value().into());
                        active.set(None);
                        hovered.set(None);
                    }}
                    onKeyDown={on_key_down}
                    leftIcon={jsx! { <MagnifyingGlassIcon size={rem_from_px(16.0)} weight={Weight::Bold} data-flx="ui.popover.searchable-list-popout.searchable-list-popout.magnifying-glass-icon" /> }}
                    role="combobox" aria-autocomplete="list" aria-expanded="true" aria-controls={list_id.clone()} aria-label={search_label}
                    aria-activedescendant={current_id}
                    data-flx="ui.popover.searchable-list-popout.searchable-list-popout.combobox.set-search-query.text" />
            </div>
            <Scroller className={cx![styles::scroller, classes.scroller]} key="searchable-list-popout-scroller" fade={false}
                data-flx="ui.popover.searchable-list-popout.searchable-list-popout.scroller">
                <div role="listbox" id={list_id} aria-label={list_label} className={styles::list}
                    data-flx="ui.popover.searchable-list-popout.searchable-list-popout.list">
                    {content}
                </div>
            </Scroller>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::moved;

    #[test]
    fn the_arrow_keys_go_round() {
        assert_eq!(moved(None, 1, 3), Some(0));
        assert_eq!(moved(Some(2), 1, 3), Some(0));
        assert_eq!(moved(Some(0), -1, 3), Some(2));
        assert_eq!(moved(Some(0), 5, 3), Some(0));
        assert_eq!(moved(Some(1), 1, 0), None);
    }
}
