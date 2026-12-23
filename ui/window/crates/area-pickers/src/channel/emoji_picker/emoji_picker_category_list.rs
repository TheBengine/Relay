// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/emoji_picker/EmojiPickerCategoryList.tsx

use base::unicode_emojis::UnicodeEmojis;
use base::{tr, Id};
use css::EmojiPicker as styles;
use icons::{
    BicycleIcon, BowlFoodIcon, ClockIcon, FlagIcon, GameControllerIcon, HeartIcon, Icon, IconRef, LeafIcon, MagnetIcon,
    SmileyIcon,
};
use shared::guild_icon::GuildIcon;
use state::guilds;
use ui_base::scroller::Scroller;
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;

/// `UnicodeEmojis.getCategoryIcon`
fn get_category_icon(category: &str) -> IconRef {
    match category {
        "nature" => LeafIcon::ICON,
        "food" => BowlFoodIcon::ICON,
        "activity" => GameControllerIcon::ICON,
        "travel" => BicycleIcon::ICON,
        "objects" => MagnetIcon::ICON,
        "symbols" => HeartIcon::ICON,
        "flags" => FlagIcon::ICON,
        _ => SmileyIcon::ICON,
    }
}

/// The rail beside the pickers; a click goes to a community or a kind of emoji.
#[component]
pub fn EmojiPickerCategoryList(
    guild_ids: Vec<Id>,
    unicode_categories: Vec<&'static str>,
    handle_category_click: Callback<Str>,
    show_frequently_used_button: bool,
) -> Node {
    let click = |category: Str| with!((handle_category_click) move || handle_category_click.call(category.clone()));
    let button = cx![styles::categoryListIcon, styles::textPrimaryMuted];
    let communities = guild_ids.iter().filter_map(|id| guilds().get_guild(*id)).map(|guild| jsx! {
        <Tooltip key={guild.id} text={guild.name.clone()} position={TooltipPosition::Left}>
            <button type="button" onClick={click(guild.id.to_string().into())} className={button.clone()}
                data-flx="channel.emoji-picker.emoji-picker-category-list.category-list-icon.category-click.button--5">
                <GuildIcon id={guild.id} name={guild.name.clone()} icon={guild.icon.clone()} className={styles::iconSize}
                    sizePx={24.0} />
            </button>
        </Tooltip>
    });
    let categories = unicode_categories.iter().map(|category| jsx! {
        <Tooltip key={*category} text={UnicodeEmojis::category_label(category).to_owned()} position={TooltipPosition::Left}>
            <button type="button" onClick={click((*category).into())} className={button.clone()}
                data-flx="channel.emoji-picker.emoji-picker-category-list.category-list-icon.category-click.button--6">
                <Icon icon={get_category_icon(category)} className={styles::iconSize}
                    data-flx="channel.emoji-picker.emoji-picker-category-list.icon-size--6" />
            </button>
        </Tooltip>
    });
    jsx! {
        <div className={styles::categoryList} data-flx="channel.emoji-picker.emoji-picker-category-list.category-list">
            <Scroller className={styles::categoryListScroll} key="emoji-picker-category-list-scroller" fade={false}
                showTrack={false} data-flx="channel.emoji-picker.emoji-picker-category-list.category-list-scroll">
                <div className={styles::listItems} data-flx="channel.emoji-picker.emoji-picker-category-list.list-items">
                    {show_frequently_used_button.then(|| jsx! {
                        <Tooltip text={tr!("Frequently used")} position={TooltipPosition::Left}>
                            <button type="button" onClick={click("frequently-used".into())} className={button.clone()}
                                data-flx="channel.emoji-picker.emoji-picker-category-list.category-list-icon.category-click.button--4">
                                <ClockIcon className={styles::iconSize}
                                    data-flx="channel.emoji-picker.emoji-picker-category-list.icon-size--4" />
                            </button>
                        </Tooltip>
                    })}
                    {communities.collect::<Vec<_>>()}
                    {categories.collect::<Vec<_>>()}
                </div>
            </Scroller>
        </div>
    }
}
