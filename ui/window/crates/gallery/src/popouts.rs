// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::{log, Scene};
use std::rc::Rc;
use ui::floating::Placement;
use ui::popover::{Popout, PopoutRender, Popouts};
use ui::searchable_list_popout::*;
use view::prelude::*;

pub const SCENES: &[Scene] = &[
    ("popouts/searchable-list", || {
        let sections = use_sections(None);
        jsx! { <List sections={sections} onSearchQueryChange={|q: Str| log(format!("query {q}"))} /> }
    }),
    ("popouts/searchable-list-chosen", chosen),
    ("popouts/searchable-list-outside", outside),
    ("popouts/searchable-list-opened", || {
        crate::menus::start();
        let sections = use_sections(None);
        let render = move |given: PopoutRender| jsx! { <List sections={sections.clone()} onRequestClose={given.on_close} /> };
        jsx! { <><Popouts /><Popout position={Placement::BOTTOM_START} render={render}><button type="button" id="open">"open"</button></Popout></> }
    }),
];

const FRUIT: &[&str] = &["Apple", "apple pie", "Pineapple", "grape", "Big Apple", "A Pretty Place", "éclair", "Eclair au chocolat", "blue-green", "banana"];
const PEOPLE: &[&str] = &["Ann", "Bob", "Čapek", "Dan Apple"];

type Sections = Rc<[SearchableListPopoutSection]>;
fn use_sections(first: Option<&'static str>) -> Sections {
    let chosen = use_state(|| first);
    let item = move |name: &&'static str| {
        let name = *name;
        SearchableListPopoutItem {
            id: name.replace(' ', "_").into(),
            aria_label: format!("Choose {name}").into(),
            search_values: vec![name.into(), format!("id{}", name.chars().count()).into()],
            is_selected: chosen.get() == Some(name),
            render: Callback::new(move |state: OptionState| {
                jsx! { <span>{name}{if state.is_active { " <" } else { "" }}{if state.is_selected { " *" } else { "" }}</span> }
            }),
            on_select: Callback::new(move |()| {
                log(format!("chosen {name}"));
                chosen.set(Some(name));
            }),
            on_context_menu: (name == "grape").then(|| Callback::new(move |e: MouseEvent| {
                e.prevent_default();
                log(format!("menu {name}"));
            })),
        }
    };
    use_memo(chosen.get(), || {
        let section = |id: &'static str, heading: Node, names: &[&'static str]| SearchableListPopoutSection {
            id: id.into(),
            heading,
            items: names.iter().map(item).collect(),
        };
        Rc::from([
            section("fruit", jsx! { <b>"Fruit"</b> }, FRUIT),
            section("people", Node::Empty, PEOPLE),
            section("none", Node::Text("Nobody".into()), &[]),
        ])
    })
}

#[component]
fn List(
    sections: Sections,
    on_request_close: Option<Callback>,
    on_search_query_change: Option<Callback<Str>>,
    disable_internal_filtering: bool,
) -> Node {
    jsx! {
        <SearchableListPopout placeholder="Search" searchInputAriaLabel="Search fruit" listAriaLabel="Fruit and people"
            noResultsLabel={jsx! { <i>"No matches"</i> }} sections={sections} onRequestClose={on_request_close}
            onSearchQueryChange={on_search_query_change} disableInternalFiltering={disable_internal_filtering} />
    }
}

fn chosen() -> Node {
    let sections = use_sections(Some("banana"));
    jsx! {
        <SearchableListPopout placeholder="Search" searchInputAriaLabel="Search fruit" listAriaLabel="Fruit and people"
            noResultsLabel={jsx! { <i>"No matches"</i> }} sections={sections} onRequestClose={|| log("close")} defaultSearchQuery="a"
            className="a" searchClassName="b" scrollerClassName="c" sectionClassName="d" sectionHeadingClassName="e" optionClassName="f"
            emptyStateClassName="g" />
    }
}

fn outside() -> Node {
    let all = use_sections(None);
    let query = use_state(|| Str::EMPTY);
    let sections = use_memo((all.clone(), query.get()), || match &*query.get() {
        "no" => Rc::from([]),
        "" => all,
        _ => all.iter().skip(1).cloned().collect(),
    });
    jsx! { <List sections={sections} disableInternalFiltering onSearchQueryChange={move |q: Str| query.set(q)} /> }
}
