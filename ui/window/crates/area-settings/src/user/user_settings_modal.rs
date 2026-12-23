// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/UserSettingsModal.tsx

use crate::dialogs::desktop_settings_view::DesktopSettingsView;
use base::tr;
use css::SettingsModalLayout as layout_styles;
use state::user::settings_utils::settings_constants::{get_settings_tabs, group_settings_tabs};
use state::user::settings_utils::settings_navigation_groups::{
    get_account_section_for_legacy_section, get_account_section_for_nested_tab, ACCOUNT_SETTINGS_TAB,
};
use state::user::settings_utils::Tab;
use std::cell::RefCell;
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::dialogs::shared::settings_modal_layout::SettingsModalContainer;
use ui::dialogs::{modal, ModalSize};
use ui::state::unsaved_changes;
use view::prelude::*;

type Select = Rc<dyn Fn(Tab, Option<Str>)>;
thread_local!(static OPEN: RefCell<Option<Select>> = const { RefCell::new(None) });

/// For the window that is open; nothing without one.
pub fn select_tab((tab, section): (Tab, Option<Str>)) {
    if let Some(select) = OPEN.with_borrow(Clone::clone) {
        select(tab, section);
    }
}

/// The tab, or the first one when it is not there.
fn resolve_visible_tab(tab: Option<Tab>) -> Tab {
    let tabs = get_settings_tabs();
    tab.filter(|tab| tabs.iter().any(|known| known.kind == *tab)).or_else(|| Some(tabs.first()?.kind)).unwrap_or(ACCOUNT_SETTINGS_TAB)
}

fn account_section(tab: Option<Tab>, section: Option<&str>) -> Option<&'static str> {
    get_account_section_for_nested_tab(tab).or_else(|| get_account_section_for_legacy_section(section))
}

#[component]
pub fn UserSettingsModal(initial_tab: Option<Tab>, initial_subtab: Option<Str>, initial_guild_id: Option<base::Id>) -> Node {
    let initial_account_section = account_section(initial_tab, initial_subtab.as_deref());
    let initial_tab = if initial_account_section.is_some() { Some(ACCOUNT_SETTINGS_TAB) } else { initial_tab };
    let initial_subtab = initial_account_section.map(Str::Static).or(initial_subtab);
    let tabs = get_settings_tabs();
    let selected_tab = use_state(|| resolve_visible_tab(initial_tab));
    let pending_section = use_state(|| None::<Str>);
    let selected = selected_tab.get();
    use_effect((), move || {
        OPEN.set(Some(Rc::new(move |tab: Tab, section: Option<Str>| {
            let account = account_section(Some(tab), section.as_deref());
            selected_tab.set(resolve_visible_tab(Some(if account.is_some() { ACCOUNT_SETTINGS_TAB } else { tab })));
            if let Some(section) = account.map(Str::Static).or(section) {
                pending_section.set(Some(section));
            }
        })));
        || OPEN.set(None)
    });
    // The tab that was open can go, such as the profile of an account that is not one's own yet.
    let resolved = resolve_visible_tab(Some(selected));
    use_effect((resolved, selected), move || {
        if resolved != selected {
            selected_tab.set(resolved);
        }
    });
    let close = move || {
        if !unsaved_changes().check(selected_tab.get()) {
            modal_commands::pop();
        }
    };
    jsx! {
        <modal::Root size={ModalSize::Fullscreen} className={layout_styles::modalRoot} onClose={close}
            data-flx="user.user-settings-modal.modal-root">
            <modal::ScreenReaderLabel text={tr!("User settings")} />
            <SettingsModalContainer fullscreen>
                <DesktopSettingsView
                    currentTab={tabs.iter().find(|tab| tab.kind == selected).cloned()}
                    groupedSettingsTabs={group_settings_tabs(tabs)}
                    selectedTab={selected}
                    onTabSelect={move |tab: Tab| selected_tab.set(tab)}
                    initialGuildId={initial_guild_id}
                    initialSubtab={initial_subtab}
                    pendingSection={pending_section}
                />
            </SettingsModalContainer>
        </modal::Root>
    }
}
