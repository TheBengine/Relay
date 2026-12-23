// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/Pagination.tsx

use crate::utils::password_manager_autocomplete::password_manager_ignore_attributes;
use crate::FocusRing;
use base::tr;
use css::Pagination as styles;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Item {
    Page(u32),
    Ellipsis(Side),
}

fn build_pagination_range(current_page: u32, total_pages: u32, max_visible: u32) -> Vec<Item> {
    let effective_max = max_visible.max(3);
    if total_pages <= effective_max {
        return (1..=total_pages).map(Item::Page).collect();
    }
    let inner_slots = effective_max - 2;
    let last_inner = total_pages - 1;
    let mut start = current_page.saturating_sub(inner_slots / 2).max(2);
    let mut end = (current_page + inner_slots.div_ceil(2)).saturating_sub(1).min(last_inner);
    while end + 1 < start + inner_slots {
        if start > 2 {
            start -= 1;
        } else if end < last_inner {
            end += 1;
        } else {
            break;
        }
    }
    let mut range = vec![Item::Page(1)];
    if start > 2 {
        range.push(Item::Ellipsis(Side::Left));
    }
    range.extend((start..=end).map(Item::Page));
    if end < last_inner {
        range.push(Item::Ellipsis(Side::Right));
    }
    range.push(Item::Page(total_pages));
    range
}

#[component]
pub fn Pagination(
    current_page: u32,
    total_pages: u32,
    visible_page_slots: u32,
    on_jump_to_page: Callback<u32>,
    disabled: bool,
    class_name: Option<Str>,
) -> Node {
    let page_jump_value = use_state(String::new);
    let active_ellipsis = use_state(|| None::<Side>);
    let input = use_ref(|| None::<web::HtmlInputElement>);
    let close = move || {
        page_jump_value.set(String::new());
        active_ellipsis.set(None);
    };
    use_effect((current_page, total_pages), close);
    use_effect(active_ellipsis.get(), move || {
        if let Some(input) = input.get().filter(|_| active_ellipsis.get().is_some()) {
            let _ = input.focus();
            input.select();
        }
    });
    if total_pages <= 1 {
        return Node::Empty;
    }
    let page_button = |page: u32| {
        let is_current = page == current_page;
        let on_click = with!((on_jump_to_page) move || {
            if !is_current {
                on_jump_to_page.call(page);
                close();
            }
        });
        jsx! {
            <FocusRing key={page} offset={-2.0} ringClassName={styles::focusRingCircular} data-flx="channel.channel-search-results.render-content.focus-ring">
                <button
                    type="button"
                    disabled={disabled}
                    onClick={on_click}
                    className={cx![styles::pageButton, (is_current, styles::pageButtonActive)]}
                    aria-current={is_current.then_some("page")}
                    aria-label={tr!("Go to page {page}", page)}
                    data-flx="channel.channel-search-results.render-content.page-button"
                >
                    {page}
                </button>
            </FocusRing>
        }
    };
    let page_input = |side: Side| {
        let name = if side == Side::Left { "left" } else { "right" };
        let id = Str::from(format!("channel-search-pagination-input-{name}"));
        let submit = with!((on_jump_to_page) move |e: AnyEvent| {
            e.prevent_default();
            // As `parseInt`: `1e2` and `1.9` are 1.
            let value = page_jump_value.get();
            let end = value.find(|c: char| !c.is_ascii_digit()).unwrap_or(value.len());
            match value.get(..end).and_then(|digits| digits.parse().ok()) {
                Some(next) if (1..=total_pages).contains(&next) && next != current_page => on_jump_to_page.call(next),
                _ => {}
            }
            close();
        });
        jsx! {
            <form key={format!("ellipsis-input-{name}")} className={styles::pageInputForm} onSubmit={submit}
                data-flx="channel.channel-search-results.render-content.page-input-form.prevent-default">
                <label htmlFor={&id} className={styles::pageInputLabel} data-flx="channel.channel-search-results.render-content.page-input-label">
                    {tr!("Go to page")}
                </label>
                <FocusRing offset={-2.0} data-flx="channel.channel-search-results.render-content.focus-ring--2">
                    <input
                        id={&id}
                        ref={input}
                        type="number"
                        disabled={disabled}
                        data-flx="channel.channel-search-results.render-content.page-input.set-page-jump-value.number"
                        {..password_manager_ignore_attributes()}
                        min={1}
                        max={total_pages}
                        inputMode="numeric"
                        value={page_jump_value.get()}
                        onChange={move |e: AnyEvent| page_jump_value.set(e.value())}
                        onBlur={close}
                        className={styles::pageInput}
                        placeholder={if side == Side::Left { "1".to_owned() } else { total_pages.to_string() }}
                    />
                </FocusRing>
            </form>
        }
    };
    let ellipsis_button = |side: Side| {
        let key = if side == Side::Left { "ellipsis-left" } else { "ellipsis-right" };
        let on_click = move || {
            active_ellipsis.set(Some(side));
            page_jump_value.set(String::new());
        };
        jsx! {
            <FocusRing key={key} offset={-2.0} ringClassName={styles::focusRingCircular} data-flx="channel.channel-search-results.render-content.focus-ring--3">
                <button
                    type="button"
                    disabled={disabled}
                    onClick={on_click}
                    className={styles::ellipsisButton}
                    aria-label={tr!("Jump to page")}
                    data-flx="channel.channel-search-results.render-content.ellipsis-button.set-active-ellipsis"
                >
                    "…"
                </button>
            </FocusRing>
        }
    };
    let items = build_pagination_range(current_page, total_pages, visible_page_slots).into_iter().map(|item| match item {
        Item::Page(page) => page_button(page),
        Item::Ellipsis(side) if active_ellipsis.get() == Some(side) => page_input(side),
        Item::Ellipsis(side) => ellipsis_button(side),
    });
    jsx! {
        <div className={cx![styles::paginationBar, class_name]} data-flx="channel.channel-search-results.render-content.pagination-bar">
            <div className={styles::paginationWrapper} data-flx="channel.channel-search-results.render-content.pagination-wrapper">
                {items.collect::<Vec<_>>()}
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(current: u32, total: u32, slots: u32) -> String {
        let items = build_pagination_range(current, total, slots).into_iter().map(|item| match item {
            Item::Page(page) => page.to_string(),
            Item::Ellipsis(Side::Left) => "<".into(),
            Item::Ellipsis(Side::Right) => ">".into(),
        });
        items.collect::<Vec<_>>().join(" ")
    }

    // The expected texts were printed by the source's own function.
    #[test]
    fn ranges() {
        assert_eq!(written(1, 0, 5), "");
        assert_eq!(written(2, 5, 5), "1 2 3 4 5");
        assert_eq!(written(1, 20, 5), "1 2 3 4 > 20");
        assert_eq!(written(10, 20, 5), "1 < 9 10 11 > 20");
        assert_eq!(written(10, 20, 6), "1 < 8 9 10 11 > 20");
        assert_eq!(written(20, 20, 5), "1 < 17 18 19 20");
        assert_eq!(written(10, 20, 1), "1 < 10 > 20");
    }
}
