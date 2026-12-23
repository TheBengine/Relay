// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/EmojiPicker.tsx

use super::emoji_picker_category_list::EmojiPickerCategoryList;
use super::emoji_picker_constants::*;
use super::emoji_picker_inspector::EmojiPickerInspector;
use super::emoji_picker_search_bar::EmojiPickerSearchBar;
use super::use_emoji_categories::{use_emoji_rows, Emojis};
use super::virtual_row::VirtualizedRow;
use crate::channel::pickers::shared::compute_columns::app_rem_scale;
use crate::channel::pickers::shared::picker_row_layout::*;
use crate::channel::pickers::shared::picker_rows::Same;
use crate::channel::pickers::shared::use_scroller_viewport::use_scroller_viewport;
use crate::channel::pickers::shared::use_virtual_picker_grid::*;
use crate::channel::shared::use_picker_grid_keyboard::PickerGridKeyboard;
use crate::expressions::expression_picker_popout::ExpressionPickerHeaderPortal;
use base::{tr, Id};
use css::EmojiPicker as styles;
use icons::{SmileySadIcon, Weight};
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use state::component_bus::EMOJI_PICKER_RERENDER;
use state::emoji::emoji::{normalize_emoji_search_query, EmojiUsageHistory};
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::expression_permission_utils::{
    check_emoji_availability, check_role_icon_emoji_availability, AvailabilityCheck,
};
use state::{channels, emoji, permission};
use std::rc::Rc;
use ui_base::accessibility::accessibility;
use ui_base::hooks::use_search_input_autofocus;
use ui_base::scroller::{use_scroller, Scroller};
use view::prelude::*;

/// Whose emojis: those that may be written in a channel, or become the picture of a role.
#[derive(Clone, Copy, PartialEq)]
struct For {
    channel: Option<Id>,
    role_icon_guild: Option<Id>,
}

impl For {
    fn availability(self, emoji: &FlatEmoji) -> AvailabilityCheck {
        match self.role_icon_guild {
            Some(guild) => check_role_icon_emoji_availability(emoji, guild),
            None => check_emoji_availability(emoji, self.channel.and_then(|id| channels().get_channel(id)).as_deref()),
        }
    }
    fn usable(self, emojis: &[Rc<FlatEmoji>]) -> Emojis {
        let usable = emojis.iter().filter(|emoji| self.availability(emoji).can_use).cloned();
        usable.collect::<Vec<_>>().into()
    }
}

#[component]
pub fn EmojiPicker(
    channel_id: Option<Id>,
    role_icon_guild_id: Option<Id>,
    #[default(EmojiUsageHistory::General)] usage_history: EmojiUsageHistory,
    /// With whether Shift is held.
    handle_select: Callback<(Rc<FlatEmoji>, bool)>,
) -> Node {
    let whose = For { channel: channel_id, role_icon_guild: role_icon_guild_id };
    let search_term = use_state(Str::default);
    let scroller = use_scroller();
    let viewport = use_scroller_viewport(scroller);
    let (on_scroll, on_resize) = (viewport.use_scroll_handler(), viewport.use_resize_handler());
    let width = viewport.size().width;
    let grid_columns = use_memo(width, || get_emoji_grid_columns(width));
    let search_input = use_ref(|| None::<HtmlElement>);
    let query = normalize_emoji_search_query(&search_term.get());
    let row_list = use_ref(|| None::<HtmlElement>);
    let list_metrics = use_picker_list_metrics(scroller, row_list);
    let emoji_data_version = use_state(|| 0u32);
    let skin_tone = emoji().skin_tone();
    let should_animate = use_should_animate(ShouldAnimateKind::Emoji, true, false, false);
    let get_availability =
        use_callback((whose, permission().version()), move |emoji: Rc<FlatEmoji>| whose.availability(&emoji));
    use_effect((), move || {
        EMOJI_PICKER_RERENDER.subscribe(move |()| emoji_data_version.update(|version| *version += 1))
    });
    use_search_input_autofocus(search_input);
    let version = emoji_data_version.get();
    let rendered = use_computed(
        (whose, query.clone(), version, usage_history),
        with!((query) move || {
            let channel = whose.channel.and_then(|id| channels().get_channel(id));
            whose.usable(&match whose.role_icon_guild {
                Some(guild) => emoji().search_for_role_icon(guild, &query),
                None => emoji().search(channel.as_deref(), &query, 0, usage_history, None),
            })
        }),
    );
    let all_emojis = use_computed((whose, version), move || {
        let channel = whose.channel.and_then(|id| channels().get_channel(id));
        whose.usable(&match whose.role_icon_guild {
            Some(guild) => emoji().get_all_emojis_for_role_icon(guild),
            None => emoji().get_all_emojis(channel.as_deref()),
        })
    });
    let is_searching = !query.is_empty();
    let shown = use_emoji_rows(is_searching, rendered.clone(), all_emojis, grid_columns, usage_history);
    let rem_scale = app_rem_scale();
    let row_offsets = use_memo((shown.rows.clone(), rem_scale, accessibility().zoom_level()), || {
        let is_header: Vec<bool> = shown.rows.iter().map(|row| row.is_header()).collect();
        Same::from(build_row_offsets(
            &is_header,
            &RowHeights {
                header_height_px: (PICKER_CATEGORY_HEADER_HEIGHT + PICKER_CATEGORY_HEADER_GAP) * rem_scale,
                row_height_px: EMOJI_ROW_HEIGHT * rem_scale,
                section_gap: EMOJI_SECTION_GAP,
            },
        ))
    });
    let grid = use_virtual_picker_grid(GridOptions {
        rows: shown.rows.clone(),
        row_offsets: row_offsets.clone(),
        scroller,
        scroll_top: viewport.scroll_top(),
        row_height_px: EMOJI_ROW_HEIGHT * rem_scale,
        list_metrics,
        lead_rows: 0,
        rendered_count: rendered.len(),
    });
    let handle_emoji_select = use_callback(
        (get_availability.clone(), handle_select.clone()),
        with!((get_availability) move |(emoji, shift): (Rc<FlatEmoji>, bool)| {
            if get_availability.call(emoji.clone()).can_use {
                handle_select.call((emoji, shift));
            }
        }),
    );
    let select_at = grid.select_at();
    let select_emoji = use_callback(
        (shown.rows.clone(), handle_emoji_select.clone()),
        with!((handle_emoji_select) move |(place, shift): (Option<Place>, bool)| {
            if let Some(emoji) = place.and_then(&select_at) {
                handle_emoji_select.call((emoji, shift));
            }
        }),
    );
    let hovered = grid.hovered.get();
    let selected = grid.selected.get();
    let should_scroll = grid.should_scroll_on_selection.get();
    let keyboard = PickerGridKeyboard {
        selected,
        sections: grid.sections.clone(),
        on_select: select_emoji,
        on_selection_change: grid.handle_selection_change.clone(),
    };
    let rows = shown.rows.iter().enumerate().skip(grid.row_window.start).take(grid.row_window.len());
    let rows = rows.map(|(index, row)| {
        let emoji_row_index = grid.row_index(index);
        let key = format!("{}-{index}", if row.is_header() { "header" } else { "emoji-row" });
        let place = style! {
            "position" => "absolute",
            "left" => px(0),
            "right" => px(0),
            "transform" => format!("translateY({}px)", row_offsets.get(index).copied().unwrap_or(0.0)),
        };
        jsx! {
            <div key={key} style={place} data-flx="channel.emoji-picker.div">
                <VirtualizedRow row={row.clone()} handleHover={grid.handle_hover.clone()}
                    handleSelect={handle_emoji_select.clone()} skinTone={skin_tone.clone()}
                    getAvailability={get_availability.clone()} shouldAnimate={should_animate}
                    selectedColumnInRow={if emoji_row_index == selected.0 { selected.1 } else { -1 }}
                    emojiRowIndex={emoji_row_index} shouldScrollOnSelection={should_scroll} />
            </div>
        }
    });
    let list =
        style! { "position" => "relative", "flex-shrink" => 0, "height" => format!("{}px", grid.content_height) };
    jsx! {
        <div className={styles::container} data-flx="channel.emoji-picker.container">
            <ExpressionPickerHeaderPortal>
                <EmojiPickerSearchBar searchTerm={search_term.get()} setSearchTerm={move |term: Str| search_term.set(term)}
                    hoveredEmoji={hovered.clone()} inputRef={search_input} keyboard={keyboard} />
            </ExpressionPickerHeaderPortal>
            <div className={styles::emojiPicker} data-flx="channel.emoji-picker.emoji-picker">
                <div className={styles::bodyWrapper} data-flx="channel.emoji-picker.body-wrapper">
                    <div className={styles::emojiPickerListWrapper} role="presentation"
                        data-flx="channel.emoji-picker.emoji-picker-list-wrapper">
                        <Scroller handle={scroller} className={cx![styles::list, styles::listWrapper]} fade={false}
                            key="emoji_picker-scroller" onScroll={on_scroll} onResize={on_resize}
                            data-flx="channel.emoji-picker.list">
                            <div ref={row_list} id={EMOJI_PICKER_GRID_ID} role="grid" aria-label={tr!("Emojis")} style={list}
                                data-flx="channel.emoji-picker.row-list">
                                {rows.collect::<Vec<_>>()}
                            </div>
                        </Scroller>
                        {rendered.is_empty().then(|| jsx! {
                            <div className={styles::emptyState} data-flx="channel.emoji-picker.empty-state">
                                <div className={styles::emptyStateInner} data-flx="channel.emoji-picker.empty-state-inner">
                                    <div className={styles::emptyIcon} data-flx="channel.emoji-picker.empty-icon">
                                        <SmileySadIcon weight={Weight::Duotone} data-flx="channel.emoji-picker.smiley-sad-icon" />
                                    </div>
                                    <div className={styles::emptyLabel} data-flx="channel.emoji-picker.empty-label">
                                        {tr!("No emojis match that search")}
                                    </div>
                                </div>
                            </div>
                        })}
                    </div>
                </div>
                {role_icon_guild_id.is_none().then(|| jsx! { <EmojiPickerInspector hoveredEmoji={hovered} /> })}
            </div>
            <EmojiPickerCategoryList guildIds={shown.guild_ids} unicodeCategories={shown.unicode_categories}
                handleCategoryClick={grid.handle_category_click.clone()}
                showFrequentlyUsedButton={shown.has_frequently_used && !is_searching} />
        </div>
    }
}
