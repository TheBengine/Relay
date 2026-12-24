// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/StickersPicker.tsx
// with sticker_picker/hooks/useStickerCategories.ts and useVirtualRows.ts

use super::sticker_picker_constants::*;
use super::sticker_picker_inspector::StickerPickerInspector;
use super::sticker_picker_search_bar::StickerPickerSearchBar;
use super::virtual_row::VirtualRowWrapper;
use crate::channel::emoji_picker::emoji_picker_category_list::EmojiPickerCategoryList;
use crate::channel::pickers::shared::picker_row_layout::*;
use crate::channel::pickers::shared::picker_rows::*;
use crate::channel::pickers::shared::use_scroller_viewport::use_scroller_viewport;
use crate::channel::pickers::shared::use_virtual_picker_grid::*;
use crate::channel::shared::picker_empty_state::PickerEmptyState;
use crate::channel::shared::use_picker_grid_keyboard::PickerGridKeyboard;
use crate::expressions::expression_picker_popout::ExpressionPickerHeaderPortal;
use base::{tr, Id};
use css::{EmojiPicker as styles, GifPicker as gif_styles};
use icons::{SmileySadIcon, StickerIcon, Weight};
use state::component_bus::STICKER_PICKER_RERENDER;
use state::expressions::expression_permission_utils::check_sticker_availability;
use state::expressions::guild_sticker::GuildSticker;
use state::{channels, emoji_sticker, permission, sticker_picker};
use std::rc::Rc;
use ui_base::accessibility::accessibility;
use ui_base::hooks::use_search_input_autofocus;
use ui_base::scroller::{use_scroller, Scroller};
use ui_base::utils::app_zoom::app_rem_scale;
use view::prelude::*;

#[derive(Clone, PartialEq)]
struct Rows {
    rows: Same<[PickerRow<GuildSticker>]>,
    guild_ids: Vec<Id>,
}

fn can_use(sticker: &GuildSticker, channel_id: Option<Id>) -> bool {
    let channel = channel_id.and_then(|id| channels().get_channel(id));
    check_sticker_availability(sticker, channel.as_deref()).can_use
}

#[component]
pub fn StickersPicker(
    channel_id: Option<Id>,
    /// With whether Shift is held.
    handle_select: Callback<(Rc<GuildSticker>, bool)>,
) -> Node {
    let search_term = use_state(Str::default);
    let scroller = use_scroller();
    let viewport = use_scroller_viewport(scroller);
    let (on_scroll, on_resize) = (viewport.use_scroll_handler(), viewport.use_resize_handler());
    let search_input = use_ref(|| None::<HtmlElement>);
    let row_list = use_ref(|| None::<HtmlElement>);
    let list_metrics = use_picker_list_metrics(scroller, row_list);
    let sticker_data_version = use_state(|| 0u32);
    let permission_version = permission().version();
    use_effect((), move || {
        STICKER_PICKER_RERENDER.subscribe(move |()| sticker_data_version.update(|version| *version += 1))
    });
    use_search_input_autofocus(search_input);
    let (term, version) = (search_term.get(), sticker_data_version.get());
    let usable = move |stickers: Vec<Rc<GuildSticker>>| -> Vec<Rc<GuildSticker>> {
        stickers.into_iter().filter(|sticker| can_use(sticker, channel_id)).collect()
    };
    let rendered = use_computed(
        (channel_id, term.clone(), version, permission_version),
        with!((term) move || {
            let channel = channel_id.and_then(|id| channels().get_channel(id));
            Rc::new(usable(emoji_sticker().search_with_channel(channel.as_deref(), &term)))
        }),
    );
    let accessible = use_computed((channel_id, version, permission_version), move || {
        Rc::new(usable(emoji_sticker().get_all_stickers()))
    });
    let has_none_at_all = emoji_sticker().get_all_stickers().is_empty();
    let width = viewport.size().width;
    let zoom_level = accessibility().zoom_level();
    let grid_columns = use_memo((width, zoom_level), || get_sticker_grid_columns(width));
    let is_searching = !term.is_empty();
    let shown = use_computed(
        (is_searching, rendered.clone(), accessible.clone(), grid_columns),
        with!((rendered, accessible) move || {
            let picker = sticker_picker();
            let by_guild = group_by_guild_in_guild_list_order(&accessible);
            let rows = build_picker_rows(PickerRowsOptions {
                is_searching,
                rendered: &rendered,
                favorites: &picker.get_favorite_stickers(&accessible),
                frequent: &picker.get_frecent_stickers(&accessible, Some(42)),
                by_guild: &by_guild,
                extra_sections: Vec::new(),
                per_row: grid_columns,
                is_collapsed: &|category| picker.is_category_collapsed(category),
                favorites_label: "Favorited",
                frequent_label: "Frequently used",
            });
            Rows { rows: rows.into(), guild_ids: by_guild.keys().copied().collect() }
        }),
    );
    let rem_scale = app_rem_scale();
    let row_height = get_fixed_sticker_row_height(rem_scale);
    let row_offsets = use_memo((shown.rows.clone(), rem_scale, zoom_level), || {
        let is_header: Vec<bool> = shown.rows.iter().map(|row| row.is_header()).collect();
        Same::from(build_row_offsets(
            &is_header,
            &RowHeights {
                header_height_px: (PICKER_CATEGORY_HEADER_HEIGHT + PICKER_CATEGORY_HEADER_GAP) * rem_scale,
                row_height_px: row_height,
                section_gap: STICKER_SECTION_GAP,
            },
        ))
    });
    let grid = use_virtual_picker_grid(GridOptions {
        rows: shown.rows.clone(),
        row_offsets: row_offsets.clone(),
        scroller,
        scroll_top: viewport.scroll_top(),
        row_height_px: row_height,
        list_metrics,
        lead_rows: 2,
        rendered_count: rendered.len(),
    });
    let previous_columns = use_ref(|| grid_columns);
    let (hovered, selected, should_scroll) = (grid.hovered, grid.selected, grid.should_scroll_on_selection);
    use_layout_effect(grid_columns, move || {
        if previous_columns.replace(grid_columns) != grid_columns {
            hovered.set(None);
            selected.set((-1, -1));
            should_scroll.set(false);
        }
    });
    let handle_sticker_select =
        use_callback((channel_id, handle_select.clone()), move |(sticker, shift): (Rc<GuildSticker>, bool)| {
            if rx::untracked(|| can_use(&sticker, channel_id)) {
                handle_select.call((sticker, shift));
            }
        });
    let select_at = grid.select_at();
    let select_sticker = use_callback(
        (shown.rows.clone(), handle_sticker_select.clone()),
        with!((handle_sticker_select) move |(place, shift): (Option<Place>, bool)| {
            if let Some(sticker) = place.and_then(&select_at) {
                handle_sticker_select.call((sticker, shift));
            }
        }),
    );
    if has_none_at_all {
        return jsx! {
            <div className={gif_styles::gifPickerContainer} data-flx="channel.stickers-picker.div">
                <div className={gif_styles::gifPickerMain} data-flx="channel.stickers-picker.div--2">
                    <PickerEmptyState icon={StickerIcon::ICON} title={tr!("No stickers yet")}
                        description={tr!("Stickers added to your communities show up here.")} />
                </div>
            </div>
        };
    }
    let keyboard = PickerGridKeyboard {
        selected: selected.get(),
        sections: grid.sections.clone(),
        on_select: select_sticker,
        on_selection_change: grid.handle_selection_change.clone(),
    };
    let rows = shown.rows.iter().enumerate().skip(grid.row_window.start).take(grid.row_window.len()).map(|(index, row)| {
        let place = style! {
            "position" => "absolute",
            "left" => px(0),
            "right" => px(0),
            "transform" => format!("translateY({}px)", row_offsets.get(index).copied().unwrap_or(0.0)),
        };
        jsx! {
            <div key={format!("{}-{index}", if row.is_header() { "header" } else { "sticker-row" })} style={place}
                data-flx="channel.stickers-picker.div--3">
                <VirtualRowWrapper row={row.clone()} handleHover={grid.handle_hover.clone()}
                    handleSelect={handle_sticker_select.clone()} selected={selected.get()}
                    stickerRowIndex={grid.row_index(index)} shouldScrollOnSelection={should_scroll.get()} channelId={channel_id} />
            </div>
        }
    });
    let list =
        style! { "position" => "relative", "flex-shrink" => 0, "height" => format!("{}px", grid.content_height) };
    jsx! {
        <div className={styles::container} data-flx="channel.stickers-picker.container">
            <ExpressionPickerHeaderPortal>
                <StickerPickerSearchBar searchTerm={term} setSearchTerm={move |term: Str| search_term.set(term)}
                    hoveredSticker={hovered.get()} inputRef={search_input} keyboard={keyboard} />
            </ExpressionPickerHeaderPortal>
            <div className={styles::emojiPicker} data-flx="channel.stickers-picker.emoji-picker">
                <div className={styles::bodyWrapper} data-flx="channel.stickers-picker.body-wrapper">
                    <div className={styles::emojiPickerListWrapper} role="presentation"
                        data-flx="channel.stickers-picker.emoji-picker-list-wrapper">
                        <Scroller handle={scroller} className={cx![styles::list, styles::listWrapper]} fade={false}
                            key="stickers-picker-scroller" onScroll={on_scroll} onResize={on_resize}
                            data-flx="channel.stickers-picker.list">
                            <div ref={row_list} style={list} data-flx="channel.stickers-picker.row-list">
                                {rows.collect::<Vec<_>>()}
                            </div>
                        </Scroller>
                        {rendered.is_empty().then(|| jsx! {
                            <div className={styles::emptyState} data-flx="channel.stickers-picker.empty-state">
                                <div className={styles::emptyStateInner} data-flx="channel.stickers-picker.empty-state-inner">
                                    <div className={styles::emptyIcon} data-flx="channel.stickers-picker.empty-icon">
                                        <SmileySadIcon weight={Weight::Duotone} data-flx="channel.stickers-picker.smiley-sad-icon" />
                                    </div>
                                    <div className={styles::emptyLabel} data-flx="channel.stickers-picker.empty-label">
                                        {tr!("No stickers match that search")}
                                    </div>
                                </div>
                            </div>
                        })}
                    </div>
                </div>
                <StickerPickerInspector hoveredSticker={hovered.get()} />
            </div>
            <EmojiPickerCategoryList guildIds={shown.guild_ids} unicodeCategories={Vec::new()}
                handleCategoryClick={grid.handle_category_click.clone()} showFrequentlyUsedButton={false} />
        </div>
    }
}
