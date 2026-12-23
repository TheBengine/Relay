// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/relationship/components/modals/AddFriendsToGroupModal.tsx

use super::add_friends_to_group_modal_utils::use_add_friends_to_group_modal_logic;
use super::copy_link_section::CopyLinkSection;
use super::friend_selector::FriendSelector;
use base::{tr, Id};
use css::{InviteModal as invite_styles, SelectorModalStyles as selector_styles};
use icons::MagnifyingGlassIcon;
use state::streamer_mode;
use std::future::Future;
use std::pin::Pin;
use ui::commands::modal_commands;
use ui::components::form::Input;
use ui::dialogs::{modal, ModalSize};
use ui::theme::rem_from_px;
use ui::{Button, Trans};
use view::prelude::*;

#[component]
pub fn AddFriendsToGroupModal(channel_id: Id) -> Node {
    let logic = use_add_friends_to_group_modal_logic(channel_id);
    let is_adding = logic.is_adding.get();
    let can_add_friends = logic.selected_user_ids.with(|selected| !selected.is_empty()) && !is_adding;
    let hide_links = streamer_mode().should_hide_invite_links();
    let link = logic.invite_link.get();
    let has_link = link.is_some();
    let is_generating = logic.is_generating_invite.get();
    let shown_link = if hide_links && has_link { tr!("Link hidden while sharing") } else { link.unwrap_or_default() };
    let generate = move || {
        view::spawn(async move {
            if hide_links {
                logic.generate_invite().await;
            } else {
                logic.generate_or_copy_invite().await;
            }
        });
    };
    let copy = Callback::new(move |()| -> Pin<Box<dyn Future<Output = bool>>> { Box::pin(logic.generate_or_copy_invite()) });
    let search_icon = jsx! {
        <MagnifyingGlassIcon size={rem_from_px(20.0)} weight="bold" className={selector_styles::searchIcon}
            data-flx="relationship.add-friends-to-group-modal.magnifying-glass-icon" />
    };
    let add = jsx! {
        <Button onClick={move || logic.add_friends()} disabled={!can_add_friends} submitting={is_adding} compact={true} fitContent={true}
            data-flx="relationship.add-friends-to-group-modal.button.add-friends">
            <Trans>{tr!("Add")}</Trans>
        </Button>
    };
    let label = if hide_links {
        jsx! { <>{tr!("Invite link is hidden while sharing:")}</> }
    } else {
        jsx! { <Trans>{tr!("or send an invite to a friend:")}</Trans> }
    };
    let create = if has_link {
        Node::Empty
    } else {
        jsx! {
            <Button onClick={generate} submitting={is_generating} compact={true} fitContent={true}
                data-flx="relationship.add-friends-to-group-modal.button.generate-or-copy-invite">
                {tr!("Create")}
            </Button>
        }
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} className={selector_styles::selectorRoot}
            data-flx="relationship.add-friends-to-group-modal.modal-root">
            <modal::Header title={tr!("Select friends")} data-flx="relationship.add-friends-to-group-modal.modal-header">
                <div className={selector_styles::headerSearch} data-flx="relationship.add-friends-to-group-modal.div">
                    <Input
                        value={logic.search_query.get()}
                        onChange={move |e: AnyEvent| logic.search_query.set(e.value().into())}
                        placeholder={tr!("Search friends")}
                        leftIcon={search_icon}
                        className={selector_styles::headerSearchInput}
                        rightElement={add}
                        data-flx="relationship.add-friends-to-group-modal.input.set-search-query"
                    />
                </div>
            </modal::Header>
            <modal::Content className={selector_styles::selectorContent} data-flx="relationship.add-friends-to-group-modal.modal-content">
                <FriendSelector
                    selectedUserIds={logic.selected_user_ids.get()}
                    onToggle={move |id| logic.toggle(id)}
                    maxSelections={logic.remaining_slots_count()}
                    excludeUserIds={logic.current_member_ids()}
                    searchQuery={logic.search_query.get()}
                    onSearchQueryChange={move |text| logic.search_query.set(text)}
                />
            </modal::Content>
            <modal::Footer className={selector_styles::selectorFooter} data-flx="relationship.add-friends-to-group-modal.modal-footer">
                <CopyLinkSection
                    label={label}
                    value={shown_link}
                    onCopy={(has_link && !hide_links).then_some(copy)}
                    copyDisabled={is_generating || hide_links}
                    placeholder={tr!("Generate invite link")}
                    rightElement={create}
                >
                    <p className={invite_styles::expirationText} data-flx="relationship.add-friends-to-group-modal.p--2">
                        <Trans>{tr!("Your invite expires in 24 hours")}</Trans>
                    </p>
                </CopyLinkSection>
            </modal::Footer>
        </modal::Root>
    }
}

pub fn open_add_friends_to_group(channel_id: Id) {
    modal_commands::push(move || jsx! { <AddFriendsToGroupModal channelId={channel_id} /> });
}
