// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/CreateDMModal.tsx

use super::create_dm_modal_utils::{use_create_dm_modal_logic, CreateDMRestrictionSlate, DUPLICATE_GROUP_MODAL_KEY};
use super::duplicate_group_confirm_modal::DuplicateGroupConfirmModal;
use super::friend_selector::FriendSelector;
use base::{tr, Id};
use css::SelectorModalStyles as selector_styles;
use icons::MagnifyingGlassIcon;
use state::channel::group_dm_utils::get_max_group_dm_other_recipients;
use ui::commands::modal_commands;
use ui::components::form::Input;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant, Trans};
use view::prelude::*;

#[component]
pub fn CreateDMModal(initial_selected_user_ids: Option<Vec<Id>>, duplicate_exclude_channel_id: Option<Id>) -> Node {
    let initial = initial_selected_user_ids.unwrap_or_default();
    let logic = use_create_dm_modal_logic(initial.clone(), duplicate_exclude_channel_id);
    let restriction = logic.restriction();
    let is_free = restriction.is_none();
    let search_query = logic.search_query;
    let create = move || {
        let Some((same, selected)) = logic.create() else { return };
        let confirm = Callback::new(move |()| logic.create_channel(selected.clone()));
        let window = move || jsx! { <DuplicateGroupConfirmModal channels={same.clone()} onConfirm={confirm.clone()} /> };
        modal_commands::push_with_key(window, DUPLICATE_GROUP_MODAL_KEY);
    };
    let search_icon = jsx! {
        <MagnifyingGlassIcon weight="bold" className={selector_styles::searchIcon} data-flx="channel.create-dm-modal.magnifying-glass-icon" />
    };
    let content = match restriction {
        Some(restriction) => jsx! { <CreateDMRestrictionSlate restriction={restriction} /> },
        None => jsx! {
            <FriendSelector
                selectedUserIds={logic.selected_user_ids()}
                onToggle={move |id| logic.toggle(id)}
                maxSelections={get_max_group_dm_other_recipients()}
                searchQuery={search_query.get()}
                onSearchQueryChange={move |text| search_query.set(text)}
                stickyUserIds={initial}
            />
        },
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} className={selector_styles::selectorRoot} data-flx="channel.create-dm-modal.modal-root">
            <modal::Header title={tr!("Select friends")} data-flx="channel.create-dm-modal.modal-header">
                {is_free.then(|| jsx! {
                    <>
                        <p className={selector_styles::subtitle} data-flx="channel.create-dm-modal.p">{tr!("Choose friends to message.")}</p>
                        <div className={selector_styles::headerSearch} data-flx="channel.create-dm-modal.div">
                            <Input
                                value={search_query.get()}
                                onChange={move |e: AnyEvent| search_query.set(e.value().into())}
                                placeholder={tr!("Search friends")}
                                leftIcon={search_icon}
                                className={selector_styles::headerSearchInput}
                                data-flx="channel.create-dm-modal.input.set-search-query"
                            />
                        </div>
                    </>
                })}
            </modal::Header>
            <modal::Content className={selector_styles::selectorContent} data-flx="channel.create-dm-modal.modal-content">{content}</modal::Content>
            <modal::Footer className={selector_styles::footer} data-flx="channel.create-dm-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={|| modal_commands::pop()} data-flx="channel.create-dm-modal.button.pop">
                    <Trans>{tr!("Cancel")}</Trans>
                </Button>
                {is_free.then(|| jsx! {
                    <Button onClick={create} disabled={logic.is_creating()} submitting={logic.is_creating()} data-flx="channel.create-dm-modal.button.create">
                        {logic.button_text()}
                    </Button>
                })}
            </modal::Footer>
        </modal::Root>
    }
}
