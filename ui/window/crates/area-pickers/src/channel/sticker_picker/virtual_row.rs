// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/sticker_picker/VirtualRow.tsx

use super::sticker_picker_constants::STICKER_GRID_TRACK_WIDTH;
use crate::channel::pickers::shared::picker_category_header_row::PickerCategoryHeaderRow;
use crate::channel::pickers::shared::picker_rows::PickerRow;
use crate::channel::pickers::shared::use_virtual_picker_grid::{Hovered, Place};
use crate::menus::sticker_context_menu_items::StickerContextMenuItems;
use css::VirtualRow as styles;
use shared::use_sticker_animation::use_sticker_animation;
use state::expressions::expression_permission_utils::check_sticker_availability;
use state::expressions::guild_sticker::GuildSticker;
use state::user::avatar_utils::get_sticker_url;
use state::{channels, sticker_picker};
use std::rc::Rc;
use ui::commands::context_menu_commands::open_from_event;
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[component]
fn StickerButton(
    sticker: Rc<GuildSticker>,
    is_selected: bool,
    should_scroll_on_selection: bool,
    /// With whether Shift is held.
    handle_select: Callback<(Rc<GuildSticker>, bool)>,
    handle_hover: Callback<Hovered<GuildSticker>>,
    place: Place,
    channel_id: Option<base::Id>,
) -> Node {
    let button = use_ref(|| None::<HtmlElement>);
    let (should_animate, interact) = use_sticker_animation(true, None, sticker.animated);
    let should_scroll = is_selected && should_scroll_on_selection;
    use_effect(should_scroll, move || {
        if let Some(button) = button.get().filter(|_| should_scroll) {
            let options = web::ScrollIntoViewOptions::new();
            options.set_block(web::ScrollLogicalPosition::Nearest);
            options.set_inline(web::ScrollLogicalPosition::Nearest);
            button.scroll_into_view_with_scroll_into_view_options(&options);
        }
    });
    let channel = channel_id.and_then(|id| channels().get_channel(id));
    let can_use = check_sticker_availability(&sticker, channel.as_deref()).can_use;
    let click = with!((sticker) move |event: MouseEvent| {
        if can_use {
            handle_select.call((sticker.clone(), event.shift_key()));
        } else {
            event.prevent_default();
            event.stop_propagation();
        }
    });
    let handle_context_menu = with!((sticker) move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        let menu = with!((sticker) move |on_close: Callback| jsx! {
            <StickerContextMenuItems sticker={sticker.clone()} onClose={on_close} />
        });
        open_from_event(&event, menu, Default::default());
    });
    let enter = with!((sticker, handle_hover, interact) move || {
        interact.call(true);
        handle_hover.call((Some(sticker.clone()), Some(place)));
    });
    let leave = with!((interact) move || {
        interact.call(false);
        handle_hover.call((None, None));
    });
    jsx! {
        <FocusRing offset={Offset::all(-2.0)}>
            <button type="button" tabIndex={-1} ref={button} onClick={click} onContextMenu={handle_context_menu}
                onMouseEnter={enter} onMouseLeave={leave}
                onFocus={with!((interact) move || interact.call(true))} onBlur={move || interact.call(false)}
                className={cx![styles::stickerButton, (is_selected, styles::selected)]}
                aria-selected={if is_selected { "true" } else { "false" }} role="option"
                data-flx="channel.sticker-picker.virtual-row.sticker-button.sticker-button.sticker-click">
                <img src={get_sticker_url(sticker.id, should_animate, Some(sticker.animated), Some(320))}
                    alt={sticker.name.clone()} className={styles::stickerImage}
                    data-flx="channel.sticker-picker.virtual-row.sticker-button.sticker-image" />
            </button>
        </FocusRing>
    }
}

#[component]
pub fn VirtualRowWrapper(
    row: PickerRow<GuildSticker>,
    handle_hover: Callback<Hovered<GuildSticker>>,
    handle_select: Callback<(Rc<GuildSticker>, bool)>,
    selected: Place,
    sticker_row_index: i32,
    should_scroll_on_selection: bool,
    channel_id: Option<base::Id>,
) -> Node {
    let stickers = match row {
        PickerRow::Items { items, .. } => items,
        PickerRow::Header(row) => {
            let category = row.category.clone();
            let is_collapsed = sticker_picker().is_category_collapsed(&category);
            return jsx! {
                <PickerCategoryHeaderRow row={row} isCollapsed={is_collapsed} guildIconClassName={styles::guildIconSmall}
                    onToggle={move || sticker_picker().toggle_category(&category)} />
            };
        }
    };
    let buttons = stickers.iter().zip(0..).map(|(sticker, column)| {
        let place = (sticker_row_index, column);
        jsx! {
            <StickerButton key={format!("{}:{}", sticker.guild_id, sticker.id)} sticker={sticker.clone()}
                isSelected={place == selected} shouldScrollOnSelection={should_scroll_on_selection}
                handleSelect={handle_select.clone()} handleHover={handle_hover.clone()} place={place} channelId={channel_id} />
        }
    });
    let columns = format!("repeat(auto-fill, {})", rem_from_px(STICKER_GRID_TRACK_WIDTH));
    jsx! {
        <div className={cx![styles::stickerGrid, styles::stickerGridFixedTrack]}
            style={style! { "grid-template-columns" => columns }}
            data-flx="channel.sticker-picker.virtual-row.virtual-row-renderer-base.sticker-grid">
            {buttons.collect::<Vec<_>>()}
        </div>
    }
}
