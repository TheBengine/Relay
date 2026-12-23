// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/shared/PickerCategoryHeaderRow.tsx

use super::picker_row_layout::PICKER_CATEGORY_HEADER_HEIGHT;
use super::picker_rows::PickerHeaderRow;
use css::EmojiPicker as styles;
use icons::{CaretDownIcon, ClockIcon, StarIcon, Weight};
use shared::guild_icon::GuildIcon;
use state::guilds;
use ui_base::theme::rem_from_px;
use view::prelude::*;

fn collapsed_caret_angle() -> i32 {
    let is_rtl =
        dom::document().document_element().and_then(|root| root.get_attribute("dir")).as_deref() == Some("rtl");
    if is_rtl {
        90
    } else {
        -90
    }
}

#[component]
pub fn PickerCategoryHeaderRow(
    row: PickerHeaderRow,
    is_collapsed: bool,
    on_toggle: Callback,
    guild_icon_class_name: Option<&'static str>,
) -> Node {
    let name = row.name;
    let leading_icon = match (&*row.category, row.guild_id) {
        ("favorites", _) => jsx! {
            <StarIcon weight={Weight::Fill} className={styles::headerIcon}
                data-flx="channel.emoji-picker.virtual-row.virtual-row-renderer.header-icon" />
        },
        ("frequently-used", _) => jsx! {
            <ClockIcon weight={Weight::Fill} className={styles::headerIcon}
                data-flx="channel.emoji-picker.virtual-row.virtual-row-renderer.header-icon--2" />
        },
        (_, Some(id)) => {
            let icon = guilds().get_guild(id).and_then(|guild| guild.icon.clone());
            match guild_icon_class_name {
                Some(class_name) => jsx! {
                    <GuildIcon id={id} name={name.clone()} icon={icon} className={class_name} sizePx={16.0} />
                },
                None => jsx! {
                    <div className={styles::headerIcon} data-flx="channel.pickers.shared.picker-category-header-row.header-icon">
                        <GuildIcon id={id} name={name.clone()} icon={icon} sizePx={16.0} />
                    </div>
                },
            }
        }
        _ => Node::Empty,
    };
    let button = style! {
        "height" => rem_from_px(PICKER_CATEGORY_HEADER_HEIGHT),
        "display" => "flex",
        "align-items" => "center",
        "padding-inline" => "0.75rem",
        "margin-bottom" => "0.5rem",
        "position" => "sticky",
        "top" => px(0),
        "z-index" => 1,
        "cursor" => "pointer",
        "border" => "none",
        "width" => "100%",
        "text-align" => "start",
        "gap" => "0.5rem",
        "min-width" => px(0),
    };
    let title = style! {
        "min-width" => px(0),
        "overflow" => "hidden",
        "text-overflow" => "ellipsis",
        "white-space" => "nowrap",
        "flex" => "0 1 auto",
    };
    let angle = if is_collapsed { collapsed_caret_angle() } else { 0 };
    let caret = style! { "transform" => format!("rotate({angle}deg)"), "margin-inline-start" => "0.5rem" };
    jsx! {
        <button type="button" onClick={move || on_toggle.run()} style={button}
            data-flx="channel.emoji-picker.virtual-row.virtual-row-renderer.category-title.toggle-category.button">
            {leading_icon}
            <div style={style! { "display" => "flex", "align-items" => "center", "flex" => "1 1 auto", "min-width" => px(0) }}
                data-flx="channel.emoji-picker.virtual-row.virtual-row-renderer.div">
                <span className={styles::categoryTitle} style={title}
                    data-flx="channel.emoji-picker.virtual-row.virtual-row-renderer.category-title">{name}</span>
                <CaretDownIcon weight={Weight::Bold} className={styles::caretIcon} style={caret}
                    data-flx="channel.emoji-picker.virtual-row.virtual-row-renderer.caret-icon" />
            </div>
        </button>
    }
}
