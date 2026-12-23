// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/KeybindsTab.tsx

//! Left out: "System-wide keybinds" and its hints, which only show on Linux in Electron.

mod actions;
mod custom_keybind_row;
mod custom_keybinds_list;
mod default_keybinds_list;
mod default_shortcut_row;

use base::tr;
use css::KeybindsTab as styles;
use custom_keybinds_list::CustomKeybindsList;
use default_keybinds_list::DefaultKeybindsList;
use icons::{MagnifyingGlassIcon, Weight};
use ui::components::form::Input;
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[component]
pub fn KeybindsTab() -> Node {
    let query = use_state(Str::default);
    let icon = jsx! { <MagnifyingGlassIcon size={rem_from_px(16.0)} weight={Weight::Bold} data-flx="user.keybinds-tab.magnifying-glass-icon" /> };
    jsx! {
        <div className={cx![styles::container, styles::containerCompact]} data-flx="user.keybinds-tab.container">
            <div className={styles::searchRow} data-flx="user.keybinds-tab.search-row">
                <Input placeholder={tr!("Search keybinds…")} leftIcon={icon} value={query.get()}
                    onChange={move |event: AnyEvent| query.set(event.value().into())} aria-label={tr!("Search keybinds")}
                    data-flx="user.keybinds-tab.input.set-search-query" />
            </div>
            <CustomKeybindsList searchQuery={query.get()} />
            <DefaultKeybindsList searchQuery={query.get()} />
        </div>
    }
}
