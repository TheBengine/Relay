// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/message_search_bar/AutocompleteOption.tsx

use super::use_message_search_autocomplete::SearchAutocomplete;
use css::MessageSearchBar as styles;
use icons::{PlusIcon, Weight};
use view::prelude::*;

/// What every row needs of the list around it.
#[derive(Clone)]
pub struct Rows {
    pub search: SearchAutocomplete,
    pub listbox_id: Str,
    pub selected: i32,
    pub hovered: i32,
}

impl Rows {
    pub fn option(&self, key: String, index: usize, children: Node) -> Node {
        let is_selected = self.selected == index as i32;
        let is_active = is_selected || self.hovered == index as i32;
        let search = self.search.clone();
        jsx! {
            <div key={key} role="option" id={format!("{}-opt-{index}", self.listbox_id)} aria-selected={is_selected} tabIndex={-1}
                onMouseEnter={with!((search) move || search.hover(Some(index)))}
                onMouseLeave={with!((search) move || search.hover(None))}
                onMouseDown={|event: MouseEvent| {
                    if event.button() == 0 {
                        event.prevent_default();
                    }
                }}
                onClick={with!((search) move || search.select(index))}
                onKeyDown={with!((search) move |event: KeyboardEvent| {
                    if matches!(event.key().as_str(), "Enter" | " ") {
                        event.prevent_default();
                        search.select(index);
                    }
                })}
                className={cx![styles::option, (is_active, styles::optionActive), (is_selected, styles::optionKeyboardFocus)]}
                data-flx="channel.message-search-bar.autocomplete-option.option.select">
                {children}
                <PlusIcon weight={Weight::Bold} className={cx![styles::optionMetaIcon, (!is_active, styles::optionMetaIconInactive)]}
                    data-flx="channel.message-search-bar.autocomplete-option.option-meta-icon" />
            </div>
        }
    }
}
