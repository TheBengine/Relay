// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/QuickCssOutline.tsx

use super::code::view::Editor;
use super::outline::{css_outline, OutlineEntry};
use super::status_bar::{EditorHandle, EditorStatus};
use base::{texts, tr};
use css::QuickCssEditor as styles;
use icons::{MagnifyingGlassIcon, XIcon};
use std::rc::Rc;
use ui::components::form::Input;
use ui_base::theme::rem_from_px;
use view::prelude::*;

const OUTLINE_REFRESH_DELAY_MS: i32 = 300;

fn entries_of(editor: &Editor) -> Rc<Vec<OutlineEntry>> {
    Rc::new(css_outline(&editor.text(), &editor.tree()))
}

#[component]
pub fn QuickCssOutline(editor: EditorHandle, status: EditorStatus, beside: bool, focus_request: u32, on_close: Callback) -> Node {
    let input_ref = use_ref(|| None::<HtmlElement>);
    let list_ref = use_ref(|| None::<HtmlElement>);
    let list_id = use_id();
    let revision = status.get().revision;
    let entries = use_state(|| entries_of(&editor.0));
    let filter = use_state(Str::default);
    let active = use_state(|| 0usize);
    use_effect((editor.clone(), revision), with!((editor) move || {
        Timer::after(OUTLINE_REFRESH_DELAY_MS, move || entries.set(entries_of(&editor.0)))
    }));
    use_effect(focus_request, move || {
        if let Some(input) = input_ref.get().filter(|_| focus_request > 0) {
            let _ = input.focus();
        }
    });
    let typed = filter.get();
    let query = typed.trim().to_lowercase();
    let all = entries.get();
    let visible: Vec<OutlineEntry> = all.iter().filter(|entry| entry.label.to_lowercase().contains(&query)).cloned().collect();
    let count = visible.len();
    let active_index = active.get().min(count.saturating_sub(1));
    let go_to = move |from: usize| {
        editor.0.go_near(from);
        editor.0.focus();
    };
    let key_down = with!((visible, go_to, on_close, list_id) move |event: KeyboardEvent| {
        let key = event.key();
        if key == "Escape" {
            event.prevent_default();
            return on_close.run();
        }
        if count == 0 {
            return;
        }
        let next = match key.as_str() {
            "ArrowDown" => active_index + 1,
            "ArrowUp" => active_index.saturating_sub(1),
            "PageDown" => active_index + 10,
            "PageUp" => active_index.saturating_sub(10),
            "Enter" => {
                event.prevent_default();
                return go_to(visible[active_index].from);
            }
            _ => return,
        };
        event.prevent_default();
        let next = next.min(count - 1);
        active.set(next);
        let selector = format!("[id=\"{list_id}-{next}\"]");
        if let Some(row) = list_ref.get().and_then(|list| list.query_selector(&selector).ok().flatten()) {
            let options = web::ScrollIntoViewOptions::new();
            options.set_block(web::ScrollLogicalPosition::Nearest);
            row.scroll_into_view_with_scroll_into_view_options(&options);
        }
    });
    let empty = if all.is_empty() {
        Some(tr!("No rules yet."))
    } else {
        (count == 0).then(|| tr!("No rules match \"{filter}\".", filter = typed.trim()))
    };
    let glass = jsx! { <MagnifyingGlassIcon size={rem_from_px(14.0)} weight="bold" data-flx="theme-settings.quick-css-outline.magnifying-glass-icon" /> };
    let rows = visible.iter().enumerate().map(|(index, entry)| {
        let from = entry.from;
        let start = format!("{}rem", 0.5 + entry.depth.min(6) as f64 * 0.75);
        jsx! {
            <button key={format!("{from}:{}", entry.label)} id={format!("{list_id}-{index}")} type="button" role="option" tabIndex={-1}
                aria-selected={index == active_index} className={cx![styles::outlineEntry, entry.is_region.then_some(styles::outlineRegion)]}
                style={style! { "padding-inline-start" => start }} onMouseDown={|event: MouseEvent| event.prevent_default()}
                onClick={with!((go_to) move || go_to(from))} data-flx="theme-settings.quick-css-outline.entry">{&entry.label}</button>
        }
    });
    let rows: Vec<Node> = rows.collect();
    jsx! {
        <div className={cx![styles::outline, if beside { styles::outlineBeside } else { styles::outlineAbove }]}
            data-flx="theme-settings.quick-css-outline.root">
            <div className={styles::outlineHeader} data-flx="theme-settings.quick-css-outline.header">
                <Input ref={input_ref} className={styles::outlineFilter} value={typed} role="combobox"
                    onChange={move |event: AnyEvent| {
                        filter.set(event.value().into());
                        active.set(0);
                    }}
                    onKeyDown={key_down} aria-expanded={count > 0} aria-controls={&list_id} aria-autocomplete="list"
                    aria-activedescendant={(count > 0).then(|| format!("{list_id}-{active_index}"))}
                    placeholder={tr!("Filter rules")} aria-label={tr!("Filter rules")} leftIcon={glass}
                    data-flx="theme-settings.quick-css-outline.filter" />
                <button type="button" className={styles::toolButton} aria-label={texts::CLOSE} onClick={move || on_close.run()}
                    data-flx="theme-settings.quick-css-outline.close">
                    <XIcon size={rem_from_px(16.0)} weight="bold" data-flx="theme-settings.quick-css-outline.x-icon" />
                </button>
            </div>
            {match empty {
                Some(empty) => jsx! {
                    <p className={styles::outlineEmpty} data-flx="theme-settings.quick-css-outline.empty">{empty}</p>
                },
                None => jsx! {
                    <div ref={list_ref} id={&list_id} role="listbox" className={styles::outlineList} aria-label={tr!("Rules in this CSS")}
                        data-flx="theme-settings.quick-css-outline.list">{rows}</div>
                },
            }}
        </div>
    }
}
