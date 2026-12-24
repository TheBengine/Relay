// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/components/quick_switcher/QuickSwitcherModal.tsx, search/state/QuickSwitcherEscapeIntent.ts

use super::entry::Entry;
use super::quick_switcher::{quick_switcher, QUICK_SWITCHER_OVERLAY_ID};
use super::result_row::{get_result_metadata, result_row, RowPlace};
use super::switch_to::switch_to;
use base::{tr, Str};
use css::QuickSwitcherModal as styles;
use ui::action_menu::context_menu_icons::SearchIcon;
use ui::components::form::Input;
use ui::dialogs::{modal, ModalTransitionPreset};
use ui::tooltip::Tooltip;
use ui::Trans;
use ui::utils::ime_composition_utils::is_ime_composing;
use ui_base::scroller::{use_scroller, Glide, Reveal, Scroller, ScrollOverflow};
use ui_base::state::layer_manager::{layer_manager, LayerType};
use view::prelude::*;

const SELECTED_ROW_SCROLL_PADDING: f64 = 10.0;

/// Escape first empties the field, then closes. Anything else that closes the window does it at once.
fn dismiss(is_escape: bool) {
    if is_escape && !quick_switcher().query.get_untracked().is_empty() {
        quick_switcher().search(Str::default());
    } else {
        quick_switcher().hide();
    }
}

fn handle_key_down(event: &KeyboardEvent) {
    let is_control = event.ctrl_key() && !event.alt_key() && !event.meta_key();
    let down = match event.key().as_str() {
        "ArrowDown" => true,
        "ArrowUp" => false,
        "n" if is_control => true,
        "p" if is_control => false,
        "Enter" => {
            event.prevent_default();
            if let Some(result) = quick_switcher().selected_result() {
                switch_to(&result);
            }
            return;
        }
        _ => return,
    };
    event.prevent_default();
    event.stop_propagation();
    quick_switcher().move_selection(down);
}

fn prefix_hint(symbol: &'static str, label: Str, number: &str) -> Node {
    const PLACE: &str = "search.quick-switcher.quick-switcher-modal.quick-switcher-modal-component";
    jsx! {
        <Tooltip text={label}>
            <span className={styles::footerCode} data-flx={format!("{PLACE}.span{number}")}>{symbol}</span>
        </Tooltip>
    }
}

fn footer() -> Node {
    jsx! {
        <div className={styles::footer} data-flx="search.quick-switcher.quick-switcher-modal.quick-switcher-modal-component.div--9">
            <Trans>"Start searches with "</Trans>
            {prefix_hint("@", tr!("People"), "")}<Trans>" "</Trans>
            {prefix_hint("#", tr!("Text channels"), "--2")}<Trans>" "</Trans>
            {prefix_hint("!", tr!("Voice channels"), "--3")}<Trans>" "</Trans>
            {prefix_hint("*", tr!("Communities"), "--4")}
            <Trans>" to narrow down results."</Trans>
        </div>
    }
}

fn empty_state(has_search_intent: bool) -> Node {
    let title = if has_search_intent { tr!("No matches found") } else { tr!("Your recent channels show up here") };
    jsx! {
        <div className={styles::emptyState} role="status" aria-live="polite"
            data-flx="search.quick-switcher.quick-switcher-modal.quick-switcher-modal-component.status--3">
            <SearchIcon size={24} className={styles::emptyStateIcon}
                data-flx="search.quick-switcher.quick-switcher-modal.quick-switcher-modal-component.search-icon" />
            <div className={styles::emptyStateTitle}
                data-flx="search.quick-switcher.quick-switcher-modal.quick-switcher-modal-component.div--5">
                {title}
            </div>
            {has_search_intent.then(|| jsx! {
                <div className={styles::emptyStateHint}
                    data-flx="search.quick-switcher.quick-switcher-modal.quick-switcher-modal-component.div--6">
                    {tr!("Try a different name or use @ / # / ! / * prefixes to filter results.")}
                </div>
            })}
        </div>
    }
}

/// The selected result, said aloud.
fn suggestion_status(query: &str, selected: Option<&Entry>, position: usize, count: usize) -> Str {
    let query = Str::from(query.trim().to_owned());
    let Some(selected) = selected else {
        return if count == 0 && !query.is_empty() { tr!("No autocomplete suggestion") } else { Str::default() };
    };
    let label = get_result_metadata(selected).label;
    if query.is_empty() {
        return tr!("Autocomplete suggestion: {label}, {selectedOptionPosition} of {resultCount}",
            label = label, selectedOptionPosition = position, resultCount = count);
    }
    tr!("Autocomplete suggestion for {trimmedQuery}: {label}, {selectedOptionPosition} of {resultCount}",
        trimmedQuery = query, label = label, selectedOptionPosition = position, resultCount = count)
}

#[component]
pub fn QuickSwitcherModal() -> Node {
    let store = quick_switcher();
    let query = store.query.get();
    let results = store.results.get();
    let selected_index = store.selected_index.get();
    let id = use_id();
    let input = use_ref(|| None::<HtmlElement>);
    let scroller = use_scroller();
    let previous_query = use_ref(|| query.clone());
    let is_keyboard_navigating = use_state(|| true);
    let is_escape = use_ref(|| false);
    let listbox_id = format!("{id}-results");
    let option_id = |index: usize| format!("{listbox_id}-option-{index}");

    use_effect((), move || {
        let intent = Listener::with(&dom::window(), "keydown", Listen { capture: true, ..Default::default() }, move |event: web::KeyboardEvent| {
            if event.key() == "Escape" {
                is_escape.set(true);
                view::set_timeout(0, move || is_escape.set(false));
            }
        });
        let escape = Listener::new(&dom::window(), "keydown", |event: web::KeyboardEvent| {
            if event.key() == "Escape" {
                event.prevent_default();
                quick_switcher().hide();
            }
        });
        (intent, escape)
    });
    use_layout_effect((), move || {
        let key = Str::from(QUICK_SWITCHER_OVERLAY_ID);
        let on_close = Callback::new(|()| dismiss(true));
        layer_manager().add_layer(LayerType::Modal, key.clone(), Some(on_close), None);
        let opened_with = untracked(|| quick_switcher().query.get());
        let focus = move || {
            let Some(input) = input.get() else { return };
            let _ = input.focus();
            let input = input.unchecked_ref::<web::HtmlInputElement>();
            // What was typed meanwhile must not be selected, or the next key replaces it.
            if input.value() == *opened_with {
                input.select();
            }
        };
        let later = later(focus);
        move || {
            drop(later);
            layer_manager().remove_layer(LayerType::Modal, &key);
        }
    });
    let selected_option = selected_index.map(option_id);
    let deps = (is_keyboard_navigating.get(), query.clone(), results.clone(), selected_index);
    use_effect(deps, with!((query, selected_option) move || {
        if previous_query.replace(query.clone()) != query {
            scroller.scroll_to(0.0, Glide::JUMP);
            return;
        }
        let option = selected_option.filter(|_| is_keyboard_navigating.get());
        let option = option.and_then(|id| dom::document().get_element_by_id(&id)?.dyn_into::<HtmlElement>().ok());
        if let Some(option) = option {
            scroller.reveal_element(&option, Reveal { padding: SELECTED_ROW_SCROLL_PADDING, ..Default::default() });
        }
    }));
    if !store.is_open.get() {
        return Node::Empty;
    }

    let result_count = results.0.iter().filter(|result| !result.is_header()).count();
    let has_search_intent = !query.trim().is_empty();
    let positions = results.0.iter().scan(0, |position, result| {
        *position += usize::from(!result.is_header());
        Some(*position)
    });
    let positions: Vec<usize> = positions.collect();
    let position_of = |index: usize| positions.get(index).copied().unwrap_or(0);
    let selected = selected_index.and_then(|index| results.0.get(index));
    let suggestion = suggestion_status(&query, selected, selected_index.map_or(0, position_of), result_count);
    let status = match result_count {
        _ if store.is_loading_member_results.get() => tr!("Searching for people…"),
        0 if has_search_intent => tr!("No matches found"),
        0 => Str::default(),
        1 => tr!("1 result available"),
        _ => tr!("{resultCount, plural, one {# result available} other {# results available}}", resultCount = result_count),
    };
    let row = |index: usize, result: &Entry| {
        let place = RowPlace {
            option_id: option_id(index),
            is_selected: selected_index == Some(index),
            position: position_of(index),
            set_size: result_count,
        };
        result_row(result, place, move || {
            if !is_keyboard_navigating.get() {
                quick_switcher().select(index);
            }
        })
    };
    let section = |(first, entries): (usize, &[Entry])| {
        let header = entries.first().filter(|entry| entry.is_header());
        let header_id = header.map(|header| format!("{listbox_id}-header-{}", header.id));
        let rows = entries.iter().enumerate().filter(|(_, entry)| !entry.is_header());
        let rows: Vec<Node> = rows.map(|(n, entry)| row(first + n, entry)).collect();
        jsx! {
            <div key={header.map_or("leading".to_owned(), |header| header.id.to_string())} className={styles::section}
                role={if header.is_some() { "group" } else { "presentation" }} aria-labelledby={header_id.clone()}
                data-flx="search.quick-switcher.quick-switcher-modal.quick-switcher-modal-component.div--7">
                {header.map(|header| jsx! {
                    <div id={header_id} className={styles::sectionHeader}
                        data-flx="search.quick-switcher.quick-switcher-modal.quick-switcher-modal-component.div--8">
                        {&header.title}
                    </div>
                })}
                {rows}
            </div>
        }
    };
    let mut first = 0;
    let sections: Vec<Node> = results
        .0
        .chunk_by(|_, next| !next.is_header())
        .map(|entries| {
            let shown = section((first, entries));
            first += entries.len();
            shown
        })
        .collect();
    let handle_close = move || {
        if !layer_manager().has_type(LayerType::ContextMenu) {
            dismiss(is_escape.replace(false));
        }
    };
    let (status_id, suggestion_id, hint_id) = (format!("{id}-status"), format!("{id}-suggestion-status"), format!("{id}-hint"));
    jsx! {
        <modal::Root centered={true} className={styles::modalRoot} onClose={handle_close} initialFocusRef={input}
            transitionPreset={ModalTransitionPreset::Quick} data-quick-switcher-modal="true"
            data-flx="search.quick-switcher.quick-switcher-modal.quick-switcher-modal-component.modal-root">
            <modal::ScreenReaderLabel text={tr!("Quick switcher")} />
            <div className={styles::container} role="group" onMouseMove={move || is_keyboard_navigating.set(false)}
                data-flx="search.quick-switcher.quick-switcher-modal.quick-switcher-modal-component.div">
                <div className={styles::header}
                    data-flx="search.quick-switcher.quick-switcher-modal.quick-switcher-modal-component.div--2">
                    // From its first moment, or the first letters land nowhere.
                    <Input id={format!("{id}-input")} ref={input} autoFocus={true} value={&query}
                        onChange={|event: AnyEvent| quick_switcher().search(event.value().into())}
                        onKeyDown={move |event: KeyboardEvent| if !is_ime_composing(&event) {
                            is_keyboard_navigating.set(true);
                            handle_key_down(&event);
                        }}
                        placeholder={tr!("Search for channels, people, or communities")} spellCheck={false}
                        className={styles::inputBackground} role="combobox" aria-autocomplete="list" aria-haspopup="listbox"
                        aria-controls={(result_count > 0).then(|| listbox_id.clone())}
                        aria-describedby={format!("{status_id} {suggestion_id} {hint_id}")} aria-expanded={result_count > 0}
                        aria-label={tr!("Quick switcher search")} aria-activedescendant={selected_option}
                        data-flx="search.quick-switcher.quick-switcher-modal.quick-switcher-modal-component.combobox.change" />
                    <div id={hint_id} className={styles::srOnly}
                        data-flx="search.quick-switcher.quick-switcher-modal.quick-switcher-modal-component.div--3">
                        {tr!("Arrow keys navigate. Enter opens, Escape closes.")}
                    </div>
                </div>
                <div className={styles::list}
                    data-flx="search.quick-switcher.quick-switcher-modal.quick-switcher-modal-component.div--4">
                    <div id={status_id} className={styles::srOnly} role="status" aria-live="polite" aria-atomic="true"
                        data-flx="search.quick-switcher.quick-switcher-modal.quick-switcher-modal-component.status">
                        {status}
                    </div>
                    <div id={suggestion_id} className={styles::srOnly} role="status" aria-live="polite" aria-atomic="true"
                        data-flx="search.quick-switcher.quick-switcher-modal.quick-switcher-modal-component.status--2">
                        {suggestion}
                    </div>
                    {if results.0.is_empty() {
                        empty_state(has_search_intent)
                    } else {
                        jsx! {
                            <Scroller key="quick_switcher-desktop-scroller" handle={scroller} className={styles::scrollerContainer}
                                overflow={ScrollOverflow::Scroll}
                                data-flx="search.quick-switcher.quick-switcher-modal.quick-switcher-modal-component.scroller">
                                <div id={&listbox_id} role="listbox" aria-label={tr!("Quick switcher results")}
                                    data-flx="search.quick-switcher.quick-switcher-modal.quick-switcher-modal-component.listbox">
                                    {sections}
                                </div>
                            </Scroller>
                        }
                    }}
                </div>
                {footer()}
            </div>
        </modal::Root>
    }
}

/// At the next frame, and once more when the window stands.
fn later(run: impl Fn() + Clone + 'static) -> impl Sized {
    let again = std::rc::Rc::new(std::cell::RefCell::new(None::<Timer>));
    let frame = Frame::next(with!((again) move |_| {
        run();
        again.replace(Some(Timer::after(10, run.clone())));
    }));
    (frame, again)
}
