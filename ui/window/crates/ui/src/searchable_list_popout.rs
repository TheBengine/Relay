// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/popover/searchable_list_popout/SearchableListPopout.tsx

use crate::components::form::Input;
use crate::utils::ime_composition_utils::is_ime_composing;
use crate::{theme::rem_from_px, Scroller};
use base::match_sorter::{match_sorter, rankings};
use css::SearchableListPopout as styles;
use icons::MagnifyingGlassIcon;
use std::collections::HashMap;
use std::rc::Rc;
use view::prelude::*;
use view::web::{HtmlInputElement, ScrollIntoViewOptions, ScrollLogicalPosition};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct OptionState {
    /// Under the pointer or chosen with the keys.
    pub is_active: bool,
    pub is_selected: bool,
}

#[derive(Clone, PartialEq)]
pub struct SearchableListPopoutItem {
    pub id: Str,
    pub aria_label: Str,
    pub render: Callback<OptionState, Node>,
    pub search_values: Vec<Str>,
    pub on_select: Callback,
    pub on_context_menu: Option<Callback<MouseEvent>>,
    pub is_selected: bool,
}

#[derive(Clone, PartialEq)]
pub struct SearchableListPopoutSection {
    pub id: Str,
    pub heading: Node,
    pub items: Vec<SearchableListPopoutItem>,
}

fn filter(sections: &Rc<[SearchableListPopoutSection]>, query: &str) -> Rc<[SearchableListPopoutSection]> {
    let found = sections.iter().filter_map(|section| {
        let values = |item: &&SearchableListPopoutItem| vec![item.search_values.clone()];
        let items: Vec<_> = match_sorter(&section.items, query, rankings::MATCHES, values).into_iter().cloned().collect();
        (!items.is_empty()).then(|| SearchableListPopoutSection { items, ..section.clone() })
    });
    found.collect()
}

/// A search over a list in sections, for the inside of a popout. The focus stays in the search; the arrows, Home, End
/// and the page keys go through the list.
#[component]
pub fn SearchableListPopout(
    class_name: Option<Str>,
    #[default(Str::EMPTY)] default_search_query: Str,
    empty_state_class_name: Option<Str>,
    list_aria_label: Str,
    no_results_label: Node,
    on_request_close: Option<Callback>,
    option_class_name: Option<Str>,
    placeholder: Str,
    scroller_class_name: Option<Str>,
    search_class_name: Option<Str>,
    search_input_aria_label: Str,
    section_class_name: Option<Str>,
    section_heading_class_name: Option<Str>,
    sections: Rc<[SearchableListPopoutSection]>,
    on_search_query_change: Option<Callback<Str>>,
    /// Whoever gives the sections has searched them already.
    disable_internal_filtering: bool,
) -> Node {
    let input = use_ref(|| None::<HtmlInputElement>);
    let option_nodes = use_ref(HashMap::<Str, HtmlElement>::new);
    let search_query = use_state(with!((default_search_query) move || default_search_query));
    let active_index = use_state(|| None::<usize>);
    let hovered_option = use_state(|| None::<Str>);
    let list_id = use_id();
    let query = search_query.get();
    let filtered_sections = use_memo((disable_internal_filtering, query.clone(), sections.clone()), || {
        if disable_internal_filtering {
            return sections.iter().filter(|section| !section.items.is_empty()).cloned().collect();
        }
        match query.trim() {
            "" => sections,
            wanted => filter(&sections, wanted),
        }
    });
    let options: Rc<[SearchableListPopoutItem]> = use_memo(filtered_sections.clone(), || {
        filtered_sections.iter().flat_map(|section| section.items.iter().cloned()).collect()
    });
    // Every search is a new list, even one with the same options in it.
    let searched = filtered_sections.as_ptr() as usize;
    let count = options.len();
    let default_active_index =
        (count > 0).then(|| options.iter().position(|option| option.is_selected).unwrap_or(0));
    let active_option = active_index.get().and_then(|index| options.get(index).cloned());
    let active_id = active_option.as_ref().map(|option| option.id.clone());
    let dom_id = with!((list_id) move |id: &str| format!("{list_id}-option-{id}"));

    use_effect((), move || {
        Frame::next(move |_| {
            if let Some(input) = input.get() {
                let _ = input.focus();
                // Only what it was opened with: the next key must not replace what was typed meanwhile.
                if input.value() == &*default_search_query {
                    input.select();
                }
            }
        })
    });
    use_effect(searched, move || {
        active_index.update(|index| *index = index.filter(|index| *index < count).or(default_active_index));
    });
    use_effect(
        (active_index.get(), searched),
        with!((active_id) move || {
            let node = active_id.and_then(|id| option_nodes.with(|nodes| nodes.get(&id).cloned()));
            if let Some(node) = node {
                let how = ScrollIntoViewOptions::new();
                how.set_block(ScrollLogicalPosition::Nearest);
                node.scroll_into_view_with_scroll_into_view_options(&how);
            }
        }),
    );
    let move_active_index = move |delta: isize| {
        if count == 0 {
            return;
        }
        active_index.update(|index| {
            *index = match *index {
                None => default_active_index,
                Some(index) => match index.checked_add_signed(delta) {
                    None => Some(count - 1),
                    Some(next) => Some(if next >= count { 0 } else { next }),
                },
            }
        });
    };
    let key_down = move |e: KeyboardEvent| {
        if is_ime_composing(&e) {
            return;
        }
        match &*e.key() {
            "ArrowDown" => move_active_index(1),
            "ArrowUp" => move_active_index(-1),
            "Home" => active_index.set((count > 0).then_some(0)),
            "End" => active_index.set(count.checked_sub(1)),
            "PageDown" => move_active_index(5),
            "PageUp" => move_active_index(-5),
            "Enter" => match &active_option {
                Some(option) => option.on_select.run(),
                None => return,
            },
            "Escape" => match &on_request_close {
                Some(close) => close.run(),
                None => return,
            },
            _ => return,
        }
        e.prevent_default();
    };
    let change = move |e: AnyEvent| {
        let query = Str::from(e.value());
        search_query.set(query.clone());
        active_index.set(None);
        hovered_option.set(None);
        if let Some(tell) = &on_search_query_change {
            tell.call(query);
        }
    };
    let option = |option: &SearchableListPopoutItem| {
        let id = option.id.clone();
        let is_active = active_id.as_ref() == Some(&id) || hovered_option.with(|hovered| hovered.as_ref() == Some(&id));
        let is_selected = option.is_selected;
        let on_select = option.on_select.clone();
        let keep = with!((id) move |node: Option<web::Element>| {
            option_nodes.update(|nodes| match node.and_then(|node| node.dyn_into().ok()) {
                Some(node) => { nodes.insert(id.clone(), node); }
                None => { nodes.remove(&id); }
            });
        });
        jsx! {
            <button
                id={dom_id(&id)}
                key={&id}
                ref={Callback::new(keep)}
                type="button"
                role="option"
                tabIndex={-1}
                aria-selected={is_selected}
                aria-label={&option.aria_label}
                className={cx![styles::option, (is_active, styles::optionActive), (is_selected, styles::optionSelected), option_class_name.clone()]}
                onMouseEnter={with!((id) move || hovered_option.set(Some(id.clone())))}
                onMouseLeave={with!((id) move || hovered_option.update(|hovered| *hovered = hovered.take().filter(|one| *one != id)))}
                onClick={move || on_select.run()}
                onContextMenu={option.on_context_menu.clone()}
                data-flx="ui.popover.searchable-list-popout.searchable-list-popout.option.select.button"
            >
                {option.render.call(OptionState { is_active, is_selected })}
            </button>
        }
    };
    let list = if filtered_sections.is_empty() {
        vec![jsx! {
            <div className={cx![styles::emptyState, empty_state_class_name]}
                data-flx="ui.popover.searchable-list-popout.searchable-list-popout.empty-state">{no_results_label}</div>
        }]
    } else {
        let section = |section: &SearchableListPopoutSection| jsx! {
            <div className={cx![styles::section, section_class_name.clone()]} key={&section.id}
                data-flx="ui.popover.searchable-list-popout.searchable-list-popout.section">
                {(!section.heading.is_empty()).then(|| jsx! {
                    <div className={cx![styles::sectionHeading, section_heading_class_name.clone()]}
                        data-flx="ui.popover.searchable-list-popout.searchable-list-popout.section-heading">{section.heading.clone()}</div>
                })}
                {section.items.iter().map(option).collect::<Vec<_>>()}
            </div>
        };
        filtered_sections.iter().map(section).collect()
    };
    let magnifier = jsx! {
        <MagnifyingGlassIcon size={rem_from_px(16)} weight="bold"
            data-flx="ui.popover.searchable-list-popout.searchable-list-popout.magnifying-glass-icon" />
    };
    jsx! {
        <div className={cx![styles::popout, class_name]} data-flx="ui.popover.searchable-list-popout.searchable-list-popout.popout">
            <div className={cx![styles::search, search_class_name]} data-flx="ui.popover.searchable-list-popout.searchable-list-popout.search">
                <Input
                    autoFocus
                    ref={input}
                    type="text"
                    placeholder={placeholder}
                    value={query}
                    onChange={change}
                    onKeyDown={key_down}
                    leftIcon={magnifier}
                    role="combobox"
                    aria-autocomplete="list"
                    aria-expanded="true"
                    aria-controls={&list_id}
                    aria-label={search_input_aria_label}
                    aria-activedescendant={active_id.as_deref().map(&dom_id)}
                    data-flx="ui.popover.searchable-list-popout.searchable-list-popout.combobox.set-search-query.text"
                />
            </div>
            <Scroller className={cx![styles::scroller, scroller_class_name]} key="searchable-list-popout-scroller" fade={false}
                data-flx="ui.popover.searchable-list-popout.searchable-list-popout.scroller">
                <div role="listbox" id={list_id} aria-label={list_aria_label} className={styles::list}
                    data-flx="ui.popover.searchable-list-popout.searchable-list-popout.list">
                    {list}
                </div>
            </Scroller>
        </div>
    }
}
